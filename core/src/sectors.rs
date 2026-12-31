//! Sectores lineales A→B, muro de muerte, orbes, combo y puntuación.
//!
//! Cada run recorre `SECTORS_PER_RUN` plantillas 16×16 autoradas: se entra por
//! el oeste `(2.5, 8.5)` mirando al este y se sale por la compuerta del este
//! `(14.5, 8.5)`. Un muro de fuego avanza desde detrás tras una gracia inicial y
//! cada baja lo empuja hacia atrás: la sangre compra distancia.

use crate::config::{
    COMBO_TIMEOUT_MS, DEATH_BURNED, EV_EXTRACT, EV_GAME_OVER, EV_HURT, EV_PICKUP,
    EV_SECTOR_CLEAR, EXIT_RADIUS, EXIT_X, EXIT_Y, HURT_FLASH_MS, MAP_SIZE, MAX_HP, ORB_HEAL,
    ORB_PICKUP_RADIUS, SCORE_BARREL, SCORE_EXTRACT, SCORE_EYE, SCORE_IMP, SCORE_SECTOR_CLEAR,
    SECTORS_PER_RUN, START_X, START_Y, TIME_BONUS_LIMIT_DS, WALL_BASE_SPEED, WALL_GRACE_MS,
    WALL_KILL_MARGIN, WALL_KILL_PUSHBACK, WALL_MIN_X, WALL_SPEED_PER_SECTOR, WALL_START_X,
};
use crate::entities::EntityKind;
use crate::map::Map;
use crate::state::GameState;

/// Orbe de energía que sueltan las bajas; cura al recogerlo.
#[derive(Clone, Debug, PartialEq)]
pub struct Orb {
    pub x: f32,
    pub y: f32,
    pub heal: i32,
}

/// Plantilla autorada de un sector.
pub struct SectorTemplate {
    pub name: &'static str,
    /// 16×16: `#` panel, `%` ladrillo, `=` pilar de peligro, `E` compuerta,
    /// `.` piso; `i` Imp, `o` Ojo, `b` Barril (marcadores de spawn sobre piso).
    pub rows: [&'static str; MAP_SIZE],
}

/// Las 5 plantillas de la run, de menos a más presión.
pub const SECTOR_TEMPLATES: [SectorTemplate; SECTORS_PER_RUN as usize] = [
    SectorTemplate {
        name: "ENTRY HALL",
        rows: [
            "################",
            "#..............#",
            "#..............#",
            "#..............#",
            "#....=....=....#",
            "#....=....=....#",
            "#...........i..#",
            "#..............#",
            "#..........bi..E",
            "#..............#",
            "#..............#",
            "#....=....=....#",
            "#....=....=....#",
            "#..............#",
            "#..............#",
            "################",
        ],
    },
    SectorTemplate {
        name: "CROSSFIRE",
        rows: [
            "################",
            "#..............#",
            "#.o....ii....o.#",
            "#..............#",
            "#...==....==...#",
            "#..............#",
            "#.....%%%%.....#",
            "#.....%%%%.....#",
            "#..............E",
            "#.....%%%%.....#",
            "#.....%%%%.....#",
            "#..............#",
            "#..b..i.....b..#",
            "#..............#",
            "#..............#",
            "################",
        ],
    },
    SectorTemplate {
        name: "PILLARS",
        rows: [
            "################",
            "#..............#",
            "#..i...oo...i..#",
            "#..............#",
            "#..==..==..==..#",
            "#..............#",
            "#....b....b....#",
            "#..............#",
            "#..............E",
            "#..............#",
            "#....b.........#",
            "#..............#",
            "#..==..==..==..#",
            "#..............#",
            "#..i........i..#",
            "################",
        ],
    },
    SectorTemplate {
        name: "GAUNTLET",
        rows: [
            "################",
            "#..............#",
            "#..o.......o...#",
            "#..............#",
            "#..b...........#",
            "#..............#",
            "#......%%%%%%..#",
            "#......%%%%%%..#",
            "#..............E",
            "#......%%%%%%..#",
            "#......%%%%%%..#",
            "#..............#",
            "#..i.b.i..b..i.#",
            "#..i...........#",
            "#.......o...b..#",
            "################",
        ],
    },
    SectorTemplate {
        name: "LAST GATE",
        rows: [
            "################",
            "#..............#",
            "#.o...iiii...o.#",
            "#..............#",
            "#..==..==..==..#",
            "#..............#",
            "#..b...i...b...#",
            "#..............#",
            "#..............E",
            "#..............#",
            "#..b........b..#",
            "#..............#",
            "#..==..==..==..#",
            "#..............#",
            "#......o.......#",
            "################",
        ],
    },
];

/// Puntos base por tipo de baja (se multiplican por el combo actual).
pub fn kill_score(kind: EntityKind) -> u32 {
    match kind {
        EntityKind::Imp => SCORE_IMP,
        EntityKind::Eye => SCORE_EYE,
        EntityKind::Barrel => SCORE_BARREL,
    }
}

impl GameState {
    /// Carga un sector (1..=SECTORS_PER_RUN): mapa de la plantilla, jugador en
    /// la entrada mirando al este, muro al inicio y entidades en los marcadores.
    pub fn load_sector(&mut self, sector: u32) {
        let idx = sector.clamp(1, SECTORS_PER_RUN) - 1;
        let tpl = &SECTOR_TEMPLATES[idx as usize];
        self.map = Map::from_rows(&tpl.rows);
        self.entities.clear();
        self.projectiles.clear();
        self.orbs.clear();
        self.particles.clear();
        for (y, row) in tpl.rows.iter().enumerate() {
            for (x, ch) in row.bytes().enumerate() {
                let kind = match ch {
                    b'i' => EntityKind::Imp,
                    b'o' => EntityKind::Eye,
                    b'b' => EntityKind::Barrel,
                    _ => continue,
                };
                self.spawn_entity(kind, x as f32 + 0.5, y as f32 + 0.5);
            }
        }
        self.sector = sector;
        self.player.x = START_X;
        self.player.y = START_Y;
        self.player.angle = 0.0;
        self.wall_x = WALL_START_X;
        self.wall_grace_ms = WALL_GRACE_MS;
    }

    pub fn sector_name(&self) -> &'static str {
        let idx = self.sector.clamp(1, SECTORS_PER_RUN) - 1;
        SECTOR_TEMPLATES[idx as usize].name
    }

    /// Velocidad del muro para el sector actual (celdas/s).
    pub fn wall_speed(&self) -> f32 {
        WALL_BASE_SPEED + WALL_SPEED_PER_SECTOR * self.sector.saturating_sub(1) as f32
    }

    /// Distancia del muro al jugador (celdas, ≥ 0).
    pub fn wall_distance(&self) -> f32 {
        (self.player.x - self.wall_x).max(0.0)
    }

    /// Tiempo estimado (ms) hasta que el muro alcance al jugador si no hay más
    /// bajas: incluye la gracia restante y el avance a la velocidad del sector.
    pub fn wall_eta_ms(&self) -> u32 {
        let remaining = (self.player.x - WALL_KILL_MARGIN - self.wall_x).max(0.0);
        let speed = self.wall_speed().max(f32::EPSILON);
        let eta = self.wall_grace_ms as f32 + remaining / speed * 1000.0;
        if eta >= u32::MAX as f32 {
            u32::MAX
        } else {
            eta.round() as u32
        }
    }

    /// Enemigos vivos ahora mismo.
    pub fn enemies_alive(&self) -> usize {
        self.entities.iter().filter(|e| e.alive).count()
    }

    /// Distancia del jugador a la zona de salida (celdas).
    pub fn exit_distance(&self) -> f32 {
        let dx = EXIT_X - self.player.x;
        let dy = EXIT_Y - self.player.y;
        (dx * dx + dy * dy).sqrt()
    }

    /// Tiempo de run en décimas de segundo (para HUD y bonus de tiempo).
    pub fn elapsed_ds(&self) -> u32 {
        (self.run_time_ms / 100).min(u32::MAX as u64) as u32
    }

    /// Avanza tiempo, comprueba la salida (antes que el muro) y mueve el muro.
    /// Devuelve `true` si la run terminó o cambió de sector en este tick.
    pub fn update_run(&mut self, dt_ms: u32) -> bool {
        self.run_time_ms = self.run_time_ms.saturating_add(dt_ms as u64);

        // 1) Salida: entrar en la zona de la compuerta gana al muro si coinciden.
        if self.exit_distance() <= EXIT_RADIUS {
            self.reach_exit();
            return true;
        }

        // 2) Muro: respeta la gracia inicial; después avanza, consume lo que queda
        //    detrás y quema si alcanza al jugador.
        let advance_ms = if self.wall_grace_ms > 0 {
            let used = self.wall_grace_ms.min(dt_ms);
            self.wall_grace_ms -= used;
            dt_ms - used
        } else {
            dt_ms
        };
        if advance_ms > 0 {
            self.wall_x += self.wall_speed() * (advance_ms as f32 / 1000.0);
        }
        self.entities.retain(|e| e.alive && e.x >= self.wall_x);
        self.projectiles.retain(|p| p.alive && p.x >= self.wall_x);
        self.orbs.retain(|o| o.x >= self.wall_x);
        if self.wall_x >= self.player.x - WALL_KILL_MARGIN {
            self.player.hp = 0;
            self.feedback.hurt_flash_ms = HURT_FLASH_MS;
            self.events.push(EV_HURT);
            self.record_death(DEATH_BURNED);
            return true;
        }
        false
    }

    /// El jugador entra en la zona de salida: siguiente sector o extracción final.
    fn reach_exit(&mut self) {
        if self.sector >= SECTORS_PER_RUN {
            self.extracted = true;
            let remaining = TIME_BONUS_LIMIT_DS.saturating_sub(self.elapsed_ds());
            let time_bonus = remaining.saturating_mul(3) / 2;
            self.score = self.score.saturating_add(SCORE_EXTRACT + time_bonus);
            self.events.push(EV_EXTRACT);
        } else {
            self.score = self.score.saturating_add(SCORE_SECTOR_CLEAR);
            self.events.push(EV_SECTOR_CLEAR);
            self.load_sector(self.sector + 1);
        }
    }

    /// Marca el fin de la run (una sola vez) con su causa.
    pub fn record_death(&mut self, cause: u8) {
        if self.game_over || self.extracted {
            return;
        }
        self.game_over = true;
        self.death_cause = cause;
        self.events.push(EV_GAME_OVER);
    }

    /// Registra una baja: combo, score, orbe y retroceso del muro.
    pub fn on_entity_killed(&mut self, kind: EntityKind, x: f32, y: f32) {
        self.kills += 1;
        self.combo = self.combo.saturating_add(1);
        self.combo_timer_ms = COMBO_TIMEOUT_MS;
        self.score = self
            .score
            .saturating_add(kill_score(kind).saturating_mul(self.combo));
        // La sangre compra distancia: el muro retrocede (nunca más allá de WALL_MIN_X).
        self.wall_x = (self.wall_x - WALL_KILL_PUSHBACK).max(WALL_MIN_X);
        self.orbs.push(Orb { x, y, heal: ORB_HEAL });
    }

    /// Decrementa el temporizador de combo y lo resetea al agotarse.
    pub fn update_combo(&mut self, dt_ms: u32) {
        if self.combo == 0 {
            return;
        }
        self.combo_timer_ms = self.combo_timer_ms.saturating_sub(dt_ms);
        if self.combo_timer_ms == 0 {
            self.combo = 0;
        }
    }

    /// Recoge orbes al alcance del jugador y cura (sin superar MAX_HP).
    pub fn update_orbs(&mut self) {
        let px = self.player.x;
        let py = self.player.y;
        let pickup_sq = ORB_PICKUP_RADIUS * ORB_PICKUP_RADIUS;
        let mut heal_total = 0;
        self.orbs.retain(|orb| {
            let dx = orb.x - px;
            let dy = orb.y - py;
            if dx * dx + dy * dy <= pickup_sq {
                heal_total += orb.heal;
                false
            } else {
                true
            }
        });
        if heal_total > 0 {
            self.player.hp = (self.player.hp + heal_total).min(MAX_HP);
            self.events.push(EV_PICKUP);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DEATH_KILLED;
    use crate::state::{GameState, InputFrame};
    use std::collections::VecDeque;

    fn count_ch(rows: &[&str; MAP_SIZE], ch: u8) -> usize {
        rows.iter().map(|r| r.bytes().filter(|&b| b == ch).count()).sum()
    }

    fn bfs_path_exists(rows: &[&str; MAP_SIZE], from: (i32, i32), to: (i32, i32)) -> bool {
        let map = Map::from_rows(rows);
        let mut seen = [[false; MAP_SIZE]; MAP_SIZE];
        let mut q = VecDeque::new();
        q.push_back(from);
        seen[from.1 as usize][from.0 as usize] = true;
        while let Some((x, y)) = q.pop_front() {
            if (x, y) == to {
                return true;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= MAP_SIZE as i32 || ny >= MAP_SIZE as i32 {
                    continue;
                }
                if seen[ny as usize][nx as usize] || map.is_wall(nx, ny) {
                    continue;
                }
                seen[ny as usize][nx as usize] = true;
                q.push_back((nx, ny));
            }
        }
        false
    }

    #[test]
    fn all_sector_templates_are_valid() {
        for (i, tpl) in SECTOR_TEMPLATES.iter().enumerate() {
            let rows = &tpl.rows;
            for (y, row) in rows.iter().enumerate() {
                assert_eq!(row.len(), MAP_SIZE, "sector {} fila {y}", i + 1);
            }
            // Borde amurallado salvo la compuerta en (15,8).
            for x in 0..MAP_SIZE {
                assert_eq!(rows[0].as_bytes()[x], b'#', "techo sector {}", i + 1);
                assert_eq!(rows[MAP_SIZE - 1].as_bytes()[x], b'#', "suelo sector {}", i + 1);
            }
            for (y, row) in rows.iter().enumerate() {
                let left = row.as_bytes()[0];
                let right = row.as_bytes()[MAP_SIZE - 1];
                assert_eq!(left, b'#', "borde oeste sector {} fila {y}", i + 1);
                if y == 8 {
                    assert_eq!(right, b'E', "compuerta sector {}", i + 1);
                } else {
                    assert_eq!(right, b'#', "borde este sector {} fila {y}", i + 1);
                }
            }
            // Entrada (1,8) y salida (14,8) son piso y hay camino entre ambas.
            assert!(!Map::from_rows(rows).is_wall(1, 8));
            assert!(!Map::from_rows(rows).is_wall(14, 8));
            assert!(
                bfs_path_exists(rows, (1, 8), (14, 8)),
                "sector {} sin camino A→B",
                i + 1
            );
            // Sin marcadores de spawn en el borde ni sobre muros.
            let map = Map::from_rows(rows);
            for (y, row) in rows.iter().enumerate() {
                for (x, ch) in row.bytes().enumerate() {
                    if matches!(ch, b'i' | b'o' | b'b') {
                        assert!(!map.is_wall(x as i32, y as i32));
                        assert!(
                            !(x == 1 && y == 8) && !(x == 14 && y == 8),
                            "spawn sobre entrada/salida en sector {}",
                            i + 1
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn sector_enemy_counts_match_the_difficulty_curve() {
        let expected = [
            (2, 0, 1), // S1 Entry Hall
            (3, 2, 2), // S2 Crossfire
            (4, 2, 3), // S3 Pillars
            (4, 3, 4), // S4 Gauntlet
            (5, 3, 4), // S5 Last Gate
        ];
        for (i, (imps, eyes, barrels)) in expected.iter().enumerate() {
            let rows = &SECTOR_TEMPLATES[i].rows;
            assert_eq!(count_ch(rows, b'i'), *imps, "imps S{}", i + 1);
            assert_eq!(count_ch(rows, b'o'), *eyes, "ojos S{}", i + 1);
            assert_eq!(count_ch(rows, b'b'), *barrels, "barriles S{}", i + 1);
        }
    }

    #[test]
    fn new_game_loads_sector_one_with_template_enemies() {
        let s = GameState::new(7);
        assert_eq!(s.sector, 1);
        assert_eq!(s.sector_name(), "ENTRY HALL");
        assert_eq!(s.wall_x, WALL_START_X);
        assert_eq!(s.wall_grace_ms, WALL_GRACE_MS);
        assert_eq!((s.player.x, s.player.y, s.player.angle), (START_X, START_Y, 0.0));
        assert_eq!(s.entities.len(), 3); // 2 Imp + 1 Barril
        assert!(s.entities.iter().all(|e| e.alive));
        assert_eq!(s.elapsed_ds(), 0);
    }

    #[test]
    fn sector_one_opens_with_configured_lane_encounter() {
        let s = GameState::new(7);
        let has = |kind: EntityKind, x: f32, y: f32| {
            s.entities.iter().any(|e| {
                e.kind == kind && (e.x - x).abs() < 1e-4 && (e.y - y).abs() < 1e-4
            })
        };
        assert!(has(EntityKind::Barrel, 11.5, 8.5));
        assert!(has(EntityKind::Imp, 12.5, 8.5));
        assert!(has(EntityKind::Imp, 12.5, 6.5));
        // Sin Imps en la fila 2: nada golpea al jugador en el primer segundo.
        assert!(s.entities.iter().all(|e| e.y > 3.5), "nada de enemigos en la fila 2");
    }

    #[test]
    fn straight_forward_clears_each_sector_without_snagging() {
        for sector in 1..=SECTORS_PER_RUN {
            let mut s = GameState::new(1);
            s.load_sector(sector);
            let mut reached = false;
            for _ in 0..300 {
                // Geometría pura: se retiran entidades para medir solo el atasco de paredes.
                s.entities.clear();
                s.update(
                    InputFrame {
                        move_y: 1.0,
                        ..InputFrame::default()
                    },
                    16,
                );
                if sector < SECTORS_PER_RUN && s.sector == sector + 1 {
                    reached = true;
                    break;
                }
                if sector == SECTORS_PER_RUN && s.extracted {
                    reached = true;
                    break;
                }
                assert!(
                    !s.game_over,
                    "sector {sector} atasco en ({:.2},{:.2})",
                    s.player.x,
                    s.player.y
                );
            }
            assert!(reached, "sector {sector} no llega a la salida en línea recta");
        }
    }

    #[test]
    fn reaching_exit_advances_sector_and_resets_room() {
        let mut s = GameState::new(1);
        // Colocar al jugador en la zona de salida del sector 1.
        s.player.x = EXIT_X;
        s.player.y = EXIT_Y;
        let score_before = s.score;
        s.update(InputFrame::default(), 16);
        assert_eq!(s.sector, 2);
        assert_eq!(s.sector_name(), "CROSSFIRE");
        assert_eq!(s.score, score_before + SCORE_SECTOR_CLEAR);
        assert_eq!((s.player.x, s.player.y, s.player.angle), (START_X, START_Y, 0.0));
        assert_eq!(s.wall_x, WALL_START_X);
        assert_eq!(s.entities.len(), 7); // S2: 3 Imp + 2 Ojos + 2 Barriles
        assert!(s.events.contains(&EV_SECTOR_CLEAR));
    }

    #[test]
    fn reaching_exit_in_last_sector_extracts_with_time_bonus() {
        let mut s = GameState::new(1);
        s.load_sector(SECTORS_PER_RUN);
        s.run_time_ms = 30_000; // 30.0 s → quedan 60.0 s
        s.player.x = EXIT_X;
        s.player.y = EXIT_Y;
        let score_before = s.score;
        s.update(InputFrame::default(), 16);
        assert!(s.extracted);
        assert!(!s.game_over);
        // Bonus: 1000 + (900 - 300) * 3 / 2 = 1000 + 900 = 1900.
        assert_eq!(s.score, score_before + 1000 + 900);
        assert!(s.events.contains(&EV_EXTRACT));

        // Congelado: más updates no cambian nada salvo tick.
        let snap = s.clone();
        s.update(InputFrame { fire: true, ..InputFrame::default() }, 16);
        assert_eq!(s.player, snap.player);
        assert_eq!(s.score, snap.score);
        assert_eq!(s.tick, snap.tick + 1);
    }

    // ------------------------------------------------------------- Muro

    #[test]
    fn wall_waits_grace_period_then_advances_at_sector_speed() {
        let mut s = GameState::new(1);
        s.entities.clear();
        s.update(InputFrame::default(), 1000);
        assert!((s.wall_x - WALL_START_X).abs() < 1e-6, "en gracia no avanza");
        assert_eq!(s.wall_grace_ms, WALL_GRACE_MS - 1000);
        s.update(InputFrame::default(), 1500);
        assert!((s.wall_x - WALL_START_X).abs() < 1e-6);
        assert_eq!(s.wall_grace_ms, 0);
        s.update(InputFrame::default(), 1000);
        assert!((s.wall_x - (WALL_START_X + 0.55)).abs() < 1e-3, "wall_x={}", s.wall_x);
        assert!((s.wall_speed() - 0.55).abs() < 1e-6);
        s.load_sector(5);
        assert!((s.wall_speed() - 0.95).abs() < 1e-4);
        assert_eq!(s.wall_grace_ms, WALL_GRACE_MS);
    }

    #[test]
    fn idle_player_in_s1_dies_to_wall_after_six_seconds() {
        let mut s = GameState::new(1);
        s.entities.clear();
        s.update(InputFrame::default(), 6045);
        assert!(!s.game_over, "aún no debe arder: wall_x={}", s.wall_x);
        assert!(s.wall_x < s.player.x - WALL_KILL_MARGIN);
        s.update(InputFrame::default(), 1);
        assert!(s.game_over);
        assert_eq!(s.death_cause, DEATH_BURNED);
        assert_eq!(s.run_time_ms, 6046);
        assert_eq!(s.elapsed_ds(), 60);
    }

    #[test]
    fn kill_pushes_wall_back_one_cell_and_clamps_at_minus_two() {
        let mut s = GameState::new(1);
        s.wall_x = 0.4;
        s.on_entity_killed(EntityKind::Imp, 9.5, 8.5);
        assert!((s.wall_x - (-0.6)).abs() < 1e-4, "wall_x={}", s.wall_x);
        s.on_entity_killed(EntityKind::Imp, 9.5, 8.5);
        assert!((s.wall_x - (-1.6)).abs() < 1e-4);
        s.on_entity_killed(EntityKind::Imp, 9.5, 8.5);
        assert_eq!(s.wall_x, WALL_MIN_X);
        assert!((s.wall_x - (-2.0)).abs() < 1e-6);
    }

    #[test]
    fn wall_burns_player_and_sets_death_cause() {
        let mut s = GameState::new(1);
        s.wall_x = s.player.x - 0.1; // dentro del margen letal
        s.update(InputFrame::default(), 100);
        assert!(s.game_over);
        assert_eq!(s.death_cause, DEATH_BURNED);
        assert_eq!(s.player.hp, 0);
        assert!(s.events.contains(&EV_HURT));
        assert!(s.events.contains(&EV_GAME_OVER));
        assert!(s.feedback.hurt_flash_ms > 0);
    }

    #[test]
    fn wall_removes_entities_projectiles_and_orbs_behind_it_without_score() {
        let mut s = GameState::new(1);
        // Imp detrás del muro (x menor que wall_x).
        s.wall_x = 6.0;
        s.player.x = 10.0;
        let kills_before = s.kills;
        s.entities.push(crate::entities::Entity {
            kind: EntityKind::Imp,
            x: 4.5,
            y: 8.5,
            hp: 30,
            max_hp: 30,
            radius: 0.32,
            alive: true,
            fire_cooldown_ms: 0,
            attack_cooldown_ms: 0,
            acquire_ms: 0,
            hit_flash_ms: 0,
            anim_ms: 0,
        });
        s.orbs.push(Orb { x: 5.5, y: 8.0, heal: 8 });
        s.update(InputFrame::default(), 16);
        // El Imp manual (4.5) y el orbe (5.5) quedaron detrás del muro: eliminados sin puntuar.
        assert!(!s
            .entities
            .iter()
            .any(|e| (e.x - 4.5).abs() < 1e-3 && (e.y - 8.5).abs() < 1e-3));
        assert!(s.entities.iter().all(|e| e.x >= s.wall_x));
        assert!(s.orbs.is_empty());
        assert_eq!(s.kills, kills_before);
    }

    #[test]
    fn exit_wins_over_wall_in_the_same_tick() {
        let mut s = GameState::new(1);
        s.player.x = EXIT_X;
        s.player.y = EXIT_Y;
        s.wall_x = EXIT_X - 0.01; // el muro también alcanzaría este tick
        s.update(InputFrame::default(), 16);
        assert_eq!(s.sector, 2);
        assert!(!s.game_over);
        assert!(!s.extracted);
    }

    #[test]
    fn lethal_damage_sets_killed_cause() {
        let mut s = GameState::new(1);
        s.player.hp = 5;
        s.damage_player(10);
        s.update(InputFrame::default(), 16);
        assert!(s.game_over);
        assert_eq!(s.death_cause, DEATH_KILLED);
    }

    #[test]
    fn elapsed_time_advances_and_freezes() {
        let mut s = GameState::new(1);
        s.entities.clear();
        s.player.x = 6.0; // lejos del muro para poder quedarse quieto 1 s
        for _ in 0..10 {
            s.update(InputFrame::default(), 100);
        }
        assert_eq!(s.elapsed_ds(), 10); // 1.0 s
        s.player.hp = 0;
        s.update(InputFrame::default(), 16);
        assert!(s.game_over);
        let ds = s.elapsed_ds();
        for _ in 0..5 {
            s.update(InputFrame::default(), 100);
        }
        assert_eq!(s.elapsed_ds(), ds);
    }

    // ------------------------------------------------------ Combo / orbes

    #[test]
    fn kills_build_combo_score_and_drop_orbs() {
        let mut s = GameState::new(1);
        s.wall_x = 5.0;
        s.on_entity_killed(EntityKind::Imp, 5.5, 8.5);
        assert_eq!(s.combo, 1);
        assert_eq!(s.score, 100);
        assert_eq!(s.combo_timer_ms, COMBO_TIMEOUT_MS);
        assert_eq!(s.kills, 1);
        assert_eq!(s.orbs.len(), 1);
        assert!((s.wall_x - 4.0).abs() < 1e-4, "wall_x={}", s.wall_x);

        s.on_entity_killed(EntityKind::Imp, 6.5, 8.5);
        assert_eq!(s.combo, 2);
        assert_eq!(s.score, 100 + 200);
        assert_eq!(s.orbs.len(), 2);

        s.on_entity_killed(EntityKind::Eye, 7.5, 8.5);
        assert_eq!(s.combo, 3);
        assert_eq!(s.score, 100 + 200 + 450);
        assert_eq!(s.orbs[2].heal, ORB_HEAL);
    }

    #[test]
    fn combo_resets_after_three_seconds_without_kills() {
        let mut s = GameState::new(1);
        s.on_entity_killed(EntityKind::Imp, 5.5, 8.5);
        for _ in 0..182 {
            s.update_combo(16);
        }
        assert_eq!(s.combo, 1);
        assert!(s.combo_timer_ms > 0 && s.combo_timer_ms <= 100);
        for _ in 0..10 {
            s.update_combo(16);
        }
        assert_eq!(s.combo, 0);
        s.on_entity_killed(EntityKind::Imp, 5.5, 8.5);
        assert_eq!(s.combo, 1);
        assert_eq!(s.score, 200);
    }

    #[test]
    fn orbs_heal_when_player_walks_over_them() {
        let mut s = GameState::new(1);
        s.player.hp = 50;
        s.orbs.push(Orb { x: START_X, y: START_Y, heal: ORB_HEAL });
        s.update_orbs();
        assert_eq!(s.player.hp, 50 + ORB_HEAL);
        assert!(s.orbs.is_empty());
        s.player.hp = MAX_HP - 2;
        s.orbs.push(Orb { x: START_X, y: START_Y, heal: ORB_HEAL });
        s.update_orbs();
        assert_eq!(s.player.hp, MAX_HP);
    }

    #[test]
    fn orb_far_away_is_not_collected() {
        let mut s = GameState::new(1);
        s.orbs.push(Orb { x: 10.5, y: 8.0, heal: ORB_HEAL });
        s.update_orbs();
        assert_eq!(s.orbs.len(), 1);
        assert_eq!(s.player.hp, MAX_HP);
    }
}
