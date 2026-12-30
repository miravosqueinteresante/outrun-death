//! Oleadas infinitas, orbes de energía, combo y score.
//!
//! Todo es determinista para una semilla dada: los spawns usan el PRNG del
//! estado y la composición de cada oleada es una función pura del número de
//! oleada.

use crate::config::{
    COMBO_TIMEOUT_MS, EV_PICKUP, EV_WAVE, MAP_SIZE, MIN_SPAWN_DISTANCE, ORB_HEAL,
    ORB_PICKUP_RADIUS, SCORE_BARREL, SCORE_EYE, SCORE_IMP, SPAWN_ATTEMPTS, SPAWN_INTERVAL_MS,
    WAVE_FIRST_SPAWN_DELAY_MS, WAVE_INTERMISSION_MS,
};
use crate::entities::EntityKind;
use crate::state::GameState;

/// Composición determinista de una oleada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WavePlan {
    pub imps: u32,
    pub eyes: u32,
    pub barrels: u32,
}

impl WavePlan {
    pub fn total(&self) -> u32 {
        self.imps + self.eyes + self.barrels
    }
}

/// Orbe de energía que sueltan las bajas; cura al recogerlo.
#[derive(Clone, Debug, PartialEq)]
pub struct Orb {
    pub x: f32,
    pub y: f32,
    pub heal: i32,
}

/// Plan de oleada: crece de forma monótona con la dificultad.
/// w1 = 2 Imp + 1 Ojo + 1 Barril (4); w2 = 2+2+1 (5); w3 = 3+2+2 (7)...
pub fn wave_plan(wave: u32) -> WavePlan {
    WavePlan {
        imps: 1 + wave.div_ceil(2),
        eyes: 1 + wave / 2,
        barrels: 1 + wave / 3,
    }
}

/// Puntos base por tipo de entidad.
pub fn kill_score(kind: EntityKind) -> u32 {
    match kind {
        EntityKind::Imp => SCORE_IMP,
        EntityKind::Eye => SCORE_EYE,
        EntityKind::Barrel => SCORE_BARREL,
    }
}

impl GameState {
    /// Prepara la oleada actual: contadores de spawn y primer retardo.
    pub fn setup_wave(&mut self) {
        let plan = wave_plan(self.wave);
        self.pending_imps = plan.imps;
        self.pending_eyes = plan.eyes;
        self.pending_barrels = plan.barrels;
        self.spawn_timer_ms = WAVE_FIRST_SPAWN_DELAY_MS;
    }

    /// Enemigos de la oleada que aún no han aparecido.
    pub fn pending_spawns(&self) -> u32 {
        self.pending_imps + self.pending_eyes + self.pending_barrels
    }

    /// Enemigos vivos ahora mismo.
    pub fn enemies_alive(&self) -> usize {
        self.entities.iter().filter(|e| e.alive).count()
    }

    /// Elige una celda libre alejada del jugador (rejection sampling determinista).
    fn find_spawn(&mut self, kind: EntityKind) -> Option<(f32, f32)> {
        let cells = (MAP_SIZE as u32) - 2;
        let min_dist_sq = MIN_SPAWN_DISTANCE * MIN_SPAWN_DISTANCE;
        for _ in 0..SPAWN_ATTEMPTS {
            let gx = (self.next_rng() % cells) as i32 + 1;
            let gy = (self.next_rng() % cells) as i32 + 1;
            if self.map.is_wall(gx, gy) {
                continue;
            }
            let x = gx as f32 + 0.5;
            let y = gy as f32 + 0.5;
            let pdx = x - self.player.x;
            let pdy = y - self.player.y;
            if pdx * pdx + pdy * pdy < min_dist_sq {
                continue;
            }
            let kind_radius = kind.radius();
            let blocked = self.entities.iter().any(|e| {
                if !e.alive {
                    return false;
                }
                let dx = e.x - x;
                let dy = e.y - y;
                let min = e.radius + kind_radius + 0.25;
                dx * dx + dy * dy < min * min
            });
            if blocked {
                continue;
            }
            return Some((x, y));
        }
        None
    }

    /// Intenta materializar el siguiente enemigo pendiente. Devuelve `true` si lo logró.
    fn spawn_next(&mut self) -> bool {
        let kind = if self.pending_imps > 0 {
            EntityKind::Imp
        } else if self.pending_eyes > 0 {
            EntityKind::Eye
        } else if self.pending_barrels > 0 {
            EntityKind::Barrel
        } else {
            return false;
        };
        let Some((x, y)) = self.find_spawn(kind) else {
            return false;
        };
        self.spawn_entity(kind, x, y);
        match kind {
            EntityKind::Imp => self.pending_imps -= 1,
            EntityKind::Eye => self.pending_eyes -= 1,
            EntityKind::Barrel => self.pending_barrels -= 1,
        }
        true
    }

    /// Avanza el spawner de oleadas: spawns espaciados, intermisión y siguiente oleada.
    pub fn update_waves(&mut self, dt_ms: u32) {
        if self.wave_intermission_ms > 0 {
            self.wave_intermission_ms = self.wave_intermission_ms.saturating_sub(dt_ms);
            if self.wave_intermission_ms == 0 {
                self.wave += 1;
                self.setup_wave();
                self.events.push(EV_WAVE);
            }
            return;
        }

        if self.pending_spawns() > 0 {
            self.spawn_timer_ms = self.spawn_timer_ms.saturating_sub(dt_ms);
            if self.spawn_timer_ms == 0 {
                if self.spawn_next() {
                    self.spawn_timer_ms = SPAWN_INTERVAL_MS;
                } else {
                    // Arena llena: reintentar pronto sin perder el ritmo.
                    self.spawn_timer_ms = 50;
                }
            }
            return;
        }

        // Oleada despejada: intermisión antes de la siguiente.
        if self.enemies_alive() == 0 {
            self.wave_intermission_ms = WAVE_INTERMISSION_MS;
        }
    }

    /// Registra una baja: sube combo, resetea su temporizador, suma score y suelta orbe.
    pub fn on_entity_killed(&mut self, kind: EntityKind, x: f32, y: f32) {
        self.kills += 1;
        self.combo = self.combo.saturating_add(1);
        self.combo_timer_ms = COMBO_TIMEOUT_MS;
        self.score = self.score.saturating_add(kill_score(kind).saturating_mul(self.combo));
        // El orbe aparece en la celda más cercana que sea piso (el barril puede
        // estar junto a una pared).
        let cx = (x.floor() as i32).clamp(1, MAP_SIZE as i32 - 2);
        let cy = (y.floor() as i32).clamp(1, MAP_SIZE as i32 - 2);
        self.orbs.push(Orb {
            x: if self.map.is_wall(cx, cy) { cx as f32 + 0.5 } else { x },
            y: if self.map.is_wall(cx, cy) { cy as f32 + 0.5 } else { y },
            heal: ORB_HEAL,
        });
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
            self.player.hp = (self.player.hp + heal_total).min(crate::config::MAX_HP);
            self.events.push(EV_PICKUP);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MAX_HP;
    use crate::entities::EntityKind;
    use crate::state::{GameState, InputFrame};

    #[test]
    fn wave_plan_grows_monotonically_and_includes_all_kinds() {
        let w1 = wave_plan(1);
        assert_eq!(w1, WavePlan { imps: 2, eyes: 1, barrels: 1 });
        assert_eq!(w1.total(), 4);
        let mut prev = 0;
        for w in 1..=30 {
            let p = wave_plan(w);
            assert!(p.imps >= 1 && p.eyes >= 1 && p.barrels >= 1, "wave {w}: {p:?}");
            assert!(p.total() > prev, "wave {w} debe crecer: {p:?} vs {prev}");
            prev = p.total();
        }
    }

    #[test]
    fn wave_spawns_all_enemies_deterministically() {
        fn run() -> GameState {
            let mut s = GameState::new(42);
            // Solo el spawner (~4 s): la oleada 1 (4 enemigos) aparece entre 0.6 y 2.6 s.
            // Aislado de combate para que el auto-fire no interfiera con el conteo.
            for _ in 0..250 {
                s.update_waves(16);
            }
            s
        }
        let a = run();
        let b = run();
        assert_eq!(a, b);
        assert_eq!(a.pending_spawns(), 0);
        assert_eq!(a.entities.len(), wave_plan(1).total() as usize);
        assert_eq!(a.enemies_alive(), a.entities.len());
        assert!(!a.game_over);
    }

    #[test]
    fn spawn_positions_are_on_floor_far_from_player_and_ordered() {
        let mut s = GameState::new(42);
        for _ in 0..wave_plan(1).total() {
            assert!(s.spawn_next(), "debe encontrar celda libre");
        }
        assert_eq!(s.pending_spawns(), 0);
        let min_sq = MIN_SPAWN_DISTANCE * MIN_SPAWN_DISTANCE - 1e-3;
        for e in &s.entities {
            assert!(!s.map.is_wall(e.x.floor() as i32, e.y.floor() as i32));
            let dx = e.x - s.player.x;
            let dy = e.y - s.player.y;
            assert!(dx * dx + dy * dy >= min_sq, "spawn cerca del jugador: {e:?}");
        }
        let count = |k: EntityKind| s.entities.iter().filter(|e| e.kind == k).count();
        assert_eq!(count(EntityKind::Imp), 2);
        assert_eq!(count(EntityKind::Eye), 1);
        assert_eq!(count(EntityKind::Barrel), 1);
        // Orden de spawn: primero los Imp, luego Ojo, luego Barril.
        assert_eq!(s.entities[0].kind, EntityKind::Imp);
        assert_eq!(s.entities[1].kind, EntityKind::Imp);
        assert_eq!(s.entities[2].kind, EntityKind::Eye);
        assert_eq!(s.entities[3].kind, EntityKind::Barrel);
    }

    #[test]
    fn kills_build_combo_score_and_drop_orbs() {
        let mut s = GameState::new(1);
        // Tres bajas consecutivas simuladas.
        s.on_entity_killed(EntityKind::Imp, 5.5, 5.5);
        assert_eq!(s.combo, 1);
        assert_eq!(s.score, 100);
        assert_eq!(s.combo_timer_ms, COMBO_TIMEOUT_MS);
        assert_eq!(s.kills, 1);
        assert_eq!(s.orbs.len(), 1);

        s.on_entity_killed(EntityKind::Imp, 6.5, 5.5);
        assert_eq!(s.combo, 2);
        assert_eq!(s.score, 100 + 200);
        assert_eq!(s.orbs.len(), 2);

        s.on_entity_killed(EntityKind::Eye, 7.5, 5.5);
        assert_eq!(s.combo, 3);
        assert_eq!(s.score, 100 + 200 + 450); // 150 * 3
        assert_eq!(s.orbs[2].heal, ORB_HEAL);
    }

    #[test]
    fn combo_resets_after_three_seconds_without_kills() {
        let mut s = GameState::new(1);
        s.on_entity_killed(EntityKind::Imp, 5.5, 5.5);
        assert_eq!(s.combo, 1);
        // 2.912 s aún mantiene el combo.
        for _ in 0..182 {
            s.update_combo(16);
        }
        assert_eq!(s.combo, 1);
        assert!(s.combo_timer_ms > 0 && s.combo_timer_ms <= 100);
        // Al superar 3.0 s se reinicia.
        for _ in 0..10 {
            s.update_combo(16);
        }
        assert_eq!(s.combo, 0);
        assert_eq!(s.combo_timer_ms, 0);
        // La siguiente baja vuelve a empezar en x1.
        s.on_entity_killed(EntityKind::Imp, 5.5, 5.5);
        assert_eq!(s.combo, 1);
        assert_eq!(s.score, 100 + 100);
    }

    #[test]
    fn orbs_heal_when_player_walks_over_them() {
        let mut s = GameState::new(1);
        s.player.hp = 50;
        s.orbs.push(Orb { x: 7.5, y: 7.5, heal: ORB_HEAL });
        s.update_orbs();
        assert_eq!(s.player.hp, 50 + ORB_HEAL);
        assert!(s.orbs.is_empty());

        // No cura por encima del máximo.
        s.player.hp = MAX_HP - 2;
        s.orbs.push(Orb { x: 7.5, y: 7.5, heal: ORB_HEAL });
        s.update_orbs();
        assert_eq!(s.player.hp, MAX_HP);
    }

    #[test]
    fn orb_far_away_is_not_collected() {
        let mut s = GameState::new(1);
        s.orbs.push(Orb { x: 10.5, y: 7.5, heal: ORB_HEAL });
        s.update_orbs();
        assert_eq!(s.orbs.len(), 1);
        assert_eq!(s.player.hp, MAX_HP);
    }

    #[test]
    fn clearing_wave_starts_next_one_after_intermission() {
        let mut s = GameState::new(7);
        // Forzar oleada 1 ya spawneada: 4 enemigos.
        for _ in 0..320 {
            s.update(InputFrame::default(), 16);
        }
        s.pending_imps = 0;
        s.pending_eyes = 0;
        s.pending_barrels = 0;
        assert!(!s.entities.is_empty());
        // Matar a todos directamente.
        for i in 0..s.entities.len() {
            s.damage_entity(i, 1000);
        }
        s.cleanup_dead();
        assert!(s.entities.is_empty());
        assert_eq!(s.wave, 1);

        // Primer update: arranca la intermisión.
        s.update(InputFrame::default(), 16);
        assert!(s.wave_intermission_ms > 0);
        for _ in 0..100 {
            s.update(InputFrame::default(), 16);
        }
        assert_eq!(s.wave, 2);
        assert_eq!(s.pending_spawns(), wave_plan(2).total());
    }

    #[test]
    fn death_sets_game_over_and_freezes_simulation() {
        let mut s = GameState::new(1);
        s.player.hp = 5;
        s.damage_player(5);
        assert_eq!(s.player.hp, 0);
        s.update(InputFrame::default(), 16);
        assert!(s.game_over);
        let snapshot = s.clone();
        // Congelado: nuevos updates no cambian el estado (salvo tick? ni eso: tick sube).
        s.update(
            InputFrame {
                move_y: 1.0,
                ..InputFrame::default()
            },
            16,
        );
        assert_eq!(s.player.x, snapshot.player.x);
        assert_eq!(s.player.y, snapshot.player.y);
        assert_eq!(s.player.hp, 0);
        assert_eq!(s.tick, snapshot.tick + 1);
    }
}
