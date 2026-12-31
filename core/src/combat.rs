//! Combate manual (botón FIRE), feedback del arma y partículas.
//!
//! La escopeta de asalto dispara mientras el jugador mantiene pulsado FIRE:
//! 5 perdigones fijos a −4°/−2°/0°/+2°/+4° con daño 6 cada uno cada 300 ms,
//! con reloj de cadencia sin deriva (el sobrante del frame pasa al siguiente ciclo).

use crate::config::{
    EV_HIT, EV_SHOT, HIT_MARKER_MS, PARTICLE_COUNT_HIT, PARTICLE_SPEED_MAX, PARTICLE_SPEED_MIN,
    PARTICLE_TTL_MAX_MS, PARTICLE_TTL_MIN_MS, PK_SPARK, SHOT_FLASH_MS, SHOT_RECOIL_MS,
    SHOTGUN_COOLDOWN_MS, SHOTGUN_HIT_RADIUS_SCALE, SHOTGUN_PELLET_ANGLES, SHOTGUN_PELLET_DAMAGE,
    SHOTGUN_RANGE,
};
use crate::raycast::cast_ray;
use crate::state::GameState;

/// Partícula de impacto en coordenadas de mundo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub ttl_ms: u32,
    /// Especie (`PK_*`): decide el color en el render.
    pub kind: u8,
}

/// Timers de feedback visual del arma y del jugador (los consume la capa Android).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeaponFeedback {
    /// Fogonazo del cañón (ms restantes).
    pub flash_ms: u32,
    /// Retroceso del viewmodel (ms restantes).
    pub recoil_ms: u32,
    /// Hit marker en el centro de la mira (ms restantes).
    pub hit_marker_ms: u32,
    /// Flash rojo en bordes por daño recibido (ms restantes).
    pub hurt_flash_ms: u32,
    /// Perdigones que impactaron en el último disparo (0..=5).
    pub pellets_hit: u8,
}

impl GameState {
    /// Decaimiento de timers y disparo manual: solo dispara si `fire_pressed`
    /// y el bombeo terminó. Llamado una vez por update.
    pub fn update_weapon(&mut self, fire_pressed: bool, dt_ms: u32) {
        let feedback = &mut self.feedback;
        feedback.flash_ms = feedback.flash_ms.saturating_sub(dt_ms);
        feedback.recoil_ms = feedback.recoil_ms.saturating_sub(dt_ms);
        feedback.hit_marker_ms = feedback.hit_marker_ms.saturating_sub(dt_ms);
        feedback.hurt_flash_ms = feedback.hurt_flash_ms.saturating_sub(dt_ms);

        // Reloj de cadencia con sobrante: si el frame cruza el final del cooldown,
        // el exceso se descuenta del siguiente ciclo para no acumular deriva.
        let mut carry_ms = 0u32;
        if self.player.fire_cooldown_ms > 0 {
            if dt_ms >= self.player.fire_cooldown_ms {
                carry_ms = dt_ms - self.player.fire_cooldown_ms;
                self.player.fire_cooldown_ms = 0;
            } else {
                self.player.fire_cooldown_ms -= dt_ms;
            }
        }
        if fire_pressed && self.player.fire_cooldown_ms == 0 && !self.is_finished() {
            self.fire_shot();
            self.player.fire_cooldown_ms = SHOTGUN_COOLDOWN_MS.saturating_sub(carry_ms);
        }
    }

    /// Un cartucho de escopeta: 5 perdigones hitscan en cono desde la posición
    /// y orientación actuales del jugador. No hace nada si la run terminó.
    pub fn fire_shot(&mut self) {
        self.player.fire_cooldown_ms = SHOTGUN_COOLDOWN_MS;
        self.feedback.flash_ms = SHOT_FLASH_MS;
        self.feedback.recoil_ms = SHOT_RECOIL_MS;
        self.feedback.pellets_hit = 0;
        self.events.push(EV_SHOT);

        let angle = self.player.angle;
        let mut pellets_hit: u8 = 0;
        for offset in SHOTGUN_PELLET_ANGLES {
            let pellet_angle = angle + offset;
            let Some(idx) =
                self.find_target_at(pellet_angle, SHOTGUN_RANGE, SHOTGUN_HIT_RADIUS_SCALE)
            else {
                continue;
            };
            // Otro perdigón pudo matarla antes (p. ej. un Barril que ya explotó).
            let Some(entity) = self.entities.get(idx) else {
                continue;
            };
            if !entity.alive {
                continue;
            }
            pellets_hit = pellets_hit.saturating_add(1);
            let (ex, ey) = (entity.x, entity.y);
            self.spawn_sparks(ex, ey, PARTICLE_COUNT_HIT, PK_SPARK);
            self.damage_entity(idx, SHOTGUN_PELLET_DAMAGE);
        }
        self.feedback.pellets_hit = pellets_hit;
        if pellets_hit > 0 {
            self.feedback.hit_marker_ms = HIT_MARKER_MS;
            self.events.push(EV_HIT);
        }
    }

    /// Entidad viva más cercana que intersecta un rayo desde el jugador a `angle`,
    /// antes de una pared. `radius_scale` ensancha el radio de impacto (perdigones).
    pub fn find_target_at(&self, angle: f32, max_range: f32, radius_scale: f32) -> Option<usize> {
        let px = self.player.x;
        let py = self.player.y;
        let (dx, dy) = (angle.cos(), angle.sin());
        let wall_dist = cast_ray(&self.map, px, py, dx, dy).distance;

        let mut best: Option<(usize, f32)> = None;
        for (i, e) in self.entities.iter().enumerate() {
            if !e.alive {
                continue;
            }
            let rx = e.x - px;
            let ry = e.y - py;
            let along = rx * dx + ry * dy;
            let hit_radius = e.radius * radius_scale;
            if along <= 0.0 || along > max_range || along > wall_dist + hit_radius {
                continue;
            }
            let perp_sq = rx * rx + ry * ry - along * along;
            if perp_sq <= hit_radius * hit_radius && best.is_none_or(|(_, bd)| along < bd) {
                best = Some((i, along));
            }
        }
        best.map(|(i, _)| i)
    }

    /// Avanza partículas: movimiento rectilíneo, paredes y TTL.
    pub fn update_particles(&mut self, dt_ms: u32, dt: f32) {
        let map = &self.map;
        for p in self.particles.iter_mut() {
            p.ttl_ms = p.ttl_ms.saturating_sub(dt_ms);
            if p.ttl_ms == 0 {
                continue;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if map.is_wall(p.x.floor() as i32, p.y.floor() as i32) {
                p.ttl_ms = 0;
            }
        }
        self.particles.retain(|p| p.ttl_ms > 0);
    }

    /// Crea chispas deterministas de la especie `kind` alrededor de (x, y).
    pub fn spawn_sparks(&mut self, x: f32, y: f32, count: u32, kind: u8) {
        for _ in 0..count {
            let angle = (self.next_rng() % 360) as f32 * (std::f32::consts::TAU / 360.0);
            let speed_var = (self.next_rng() % 1000) as f32 / 1000.0;
            let speed = PARTICLE_SPEED_MIN + speed_var * (PARTICLE_SPEED_MAX - PARTICLE_SPEED_MIN);
            let span = PARTICLE_TTL_MAX_MS - PARTICLE_TTL_MIN_MS + 1;
            let ttl = PARTICLE_TTL_MIN_MS + self.next_rng() % span;
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                ttl_ms: ttl,
                kind,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        EV_EXPLOSION, EV_GAME_OVER, EV_HURT, HURT_FLASH_MS, MAP_SIZE, MAX_HP, PARTICLE_COUNT_DEATH,
        PARTICLE_COUNT_EXPLOSION, PK_BLOOD, PK_EMBER, SHOT_FLASH_MS, SHOT_RECOIL_MS,
    };
    use crate::entities::EntityKind;
    use crate::map::Map;
    use crate::state::{GameState, InputFrame};

    /// Estado del sector 1 sin enemigos de plantilla (los coloca cada test) y con
    /// el jugador en el centro de la sala, lejos del muro (que avanza desde atrás).
    fn empty_state() -> GameState {
        let mut s = GameState::new(1);
        s.entities.clear();
        s.player.x = 6.0;
        s.player.y = 8.0;
        s
    }

    fn fire_input() -> InputFrame {
        InputFrame {
            fire: true,
            ..InputFrame::default()
        }
    }

    #[test]
    fn no_fire_without_button_even_with_enemy_on_crosshair() {
        let mut s = empty_state();
        let imp = s.spawn_entity(EntityKind::Imp, 9.0, 8.0); // justo en la retícula
        s.update(InputFrame::default(), 16);
        assert_eq!(s.entities[imp].hp, 30);
        assert_eq!(s.player.fire_cooldown_ms, 0);
        assert!(!s.events.contains(&EV_SHOT));
        assert_eq!(s.feedback.flash_ms, 0);
    }

    #[test]
    fn holding_fire_shoots_at_shotgun_cadence_without_drift() {
        // 1600 ms con FIRE mantenido: 6 disparos a 0/300/600/900/1200/1500 ms
        // sea cual sea el dt del frame (sin deriva por redondeo del cooldown).
        for dt in [16u32, 17, 33] {
            let mut s = empty_state();
            let mut shots = 0;
            let mut elapsed = 0;
            while elapsed < 1600 {
                s.update(fire_input(), dt);
                elapsed += dt;
                if s.events.contains(&EV_SHOT) {
                    shots += 1;
                }
            }
            assert_eq!(shots, 6, "dt={dt} ms en 1600 ms");
        }
    }

    #[test]
    fn at_most_one_shot_per_tick_on_hold() {
        let mut s = empty_state();
        for _ in 0..40 {
            s.update(fire_input(), 33);
            assert!(s.events.iter().filter(|&&e| e == EV_SHOT).count() <= 1);
        }
    }

    #[test]
    fn ttk_imp_at_five_cells_is_one_shot_and_at_eight_cells_two_shots() {
        // 5 celdas: los 5 perdigones impactan → 30 de daño → muerte en el primer disparo.
        let mut s = empty_state();
        s.spawn_entity(EntityKind::Imp, 11.0, 8.0);
        s.update(fire_input(), 16);
        assert!(s.entities.is_empty(), "Imp a 5 c debe morir de un disparo");
        assert_eq!(s.kills, 1);
        assert_eq!(s.feedback.pellets_hit, 5);

        // 8 celdas: solo 3 perdigones (centro y ±2°) impactan → 18 de daño → 12 hp;
        // el segundo disparo a los 300 ms lo remata (aunque el Imp se acerque).
        let mut s = empty_state();
        s.spawn_entity(EntityKind::Imp, 14.0, 8.0);
        s.update(fire_input(), 16);
        assert_eq!(s.entities.len(), 1);
        assert_eq!(s.entities[0].hp, 30 - 3 * SHOTGUN_PELLET_DAMAGE);
        assert_eq!(s.feedback.pellets_hit, 3);
        for _ in 0..25 {
            s.update(fire_input(), 16);
        }
        assert!(s.entities.is_empty(), "Imp a 8 c debe morir con 2 disparos a 300 ms");
        assert_eq!(s.kills, 1);
    }

    #[test]
    fn close_imp_dies_in_one_shot_and_sets_feedback() {
        let mut s = empty_state();
        s.spawn_entity(EntityKind::Imp, 9.0, 8.0); // a 3 celdas
        s.update(fire_input(), 16);
        // El Imp muere y cleanup_dead lo retira en el mismo update.
        assert!(s.entities.is_empty(), "los 5 perdigones deben matar al Imp a 3 celdas");
        assert_eq!(s.player.fire_cooldown_ms, SHOTGUN_COOLDOWN_MS);
        assert_eq!(s.feedback.flash_ms, SHOT_FLASH_MS);
        assert_eq!(s.feedback.recoil_ms, SHOT_RECOIL_MS);
        assert!(s.feedback.hit_marker_ms > 0);
        assert!(s.events.contains(&EV_SHOT));
        assert!(s.events.contains(&EV_HIT));
        // 5 perdigones × chispas de impacto + sangre de la muerte del Imp.
        assert_eq!(
            s.particles.len(),
            5 * PARTICLE_COUNT_HIT as usize + PARTICLE_COUNT_DEATH as usize
        );
        assert!(s.particles.iter().any(|p| p.kind == PK_SPARK));
        assert!(s.particles.iter().any(|p| p.kind == PK_BLOOD));
        // Baja: combo, score, orbe y empuje del muro.
        assert_eq!(s.kills, 1);
        assert_eq!(s.combo, 1);
        assert_eq!(s.score, 100);
        assert_eq!(s.orbs.len(), 1);
    }

    #[test]
    fn spread_pellets_hit_pattern_matches_fixed_angles() {
        // Ojo a 8 celdas: ±4° se abren más que su radio de impacto; centro y ±2° aciertan.
        let mut s = empty_state();
        let eye = s.spawn_entity(EntityKind::Eye, 14.0, 8.0);
        s.entities[eye].hp = 100;
        s.entities[eye].max_hp = 100;
        s.update(fire_input(), 16);
        assert_eq!(s.entities[eye].hp, 100 - 3 * SHOTGUN_PELLET_DAMAGE);
        assert_eq!(s.feedback.pellets_hit, 3);
        assert!(s.feedback.hit_marker_ms > 0);

        // A 3 celdas los 5 perdigones impactan.
        let mut s = empty_state();
        let eye = s.spawn_entity(EntityKind::Eye, 9.0, 8.0);
        s.entities[eye].hp = 100;
        s.update(fire_input(), 16);
        assert_eq!(s.entities[eye].hp, 100 - 5 * SHOTGUN_PELLET_DAMAGE);
        assert_eq!(s.feedback.pellets_hit, 5);
    }

    #[test]
    fn shotgun_is_blocked_by_walls() {
        let mut s = empty_state();
        // Pilar improvisado en la columna 9 (filas 7-9) entre jugador (x=6) y Ojo (x=11.5).
        let mut rows = ["#..............#"; MAP_SIZE];
        rows[0] = "################";
        rows[MAP_SIZE - 1] = "################";
        rows[7] = "#........=.....#";
        rows[8] = "#........=.....E";
        rows[9] = "#........=.....#";
        s.map = Map::from_rows(&rows);
        let eye = s.spawn_entity(EntityKind::Eye, 11.5, 8.0);
        s.update(fire_input(), 16);
        assert_eq!(s.entities[eye].hp, 20);
        assert!(!s.events.contains(&EV_HIT));
        assert_eq!(s.particles.len(), 0);
        // El disparo sí ocurrió (fogonazo y evento), simplemente no impactó.
        assert!(s.events.contains(&EV_SHOT));
        assert!(s.feedback.flash_ms > 0);
    }

    #[test]
    fn barrel_chain_and_wall_pushback_per_kill() {
        let mut s = empty_state();
        s.wall_x = 3.0;
        let barrel = s.spawn_entity(EntityKind::Barrel, 9.0, 8.0); // a 3 celdas
        let imp = s.spawn_entity(EntityKind::Imp, 10.0, 8.0); // a 1.0 del barril
        // A 3 celdas todos los perdigones golpean primero al barril (2 lo matan);
        // la explosión deja al Imp con 3 HP y un perdigón posterior lo remata.
        let _ = (barrel, imp);
        s.update(fire_input(), 16);
        assert!(s.entities.is_empty(), "barril e Imp deben morir");
        assert!(s.events.contains(&EV_EXPLOSION));
        assert!(s.particles.iter().any(|p| p.kind == PK_EMBER));
        assert!(s.particles.len() >= PARTICLE_COUNT_EXPLOSION as usize);
        assert_eq!(s.kills, 2, "barril + imp");
        // Dos bajas ⇒ el muro retrocede 1.0 celda por baja (en gracia no avanza).
        let expected = 3.0 - 2.0;
        assert!((s.wall_x - expected).abs() < 1e-3, "wall_x={}", s.wall_x);
        assert_eq!(s.score, 75 + 200);
        assert_eq!(s.combo, 2);
    }

    #[test]
    fn s1_straight_shot_kills_barrel_and_imp_in_one_shot() {
        let mut s = GameState::new(1);
        let wall_before = s.wall_x;
        s.update(fire_input(), 16);
        assert!(s.events.contains(&EV_SHOT));
        assert!(s.events.contains(&EV_EXPLOSION));
        assert_eq!(s.kills, 2, "barril + Imp en línea desde el spawn");
        // Queda vivo solo el Imp de la fila 6 (que avanza un paso de 16 ms hacia el jugador).
        assert_eq!(s.entities.len(), 1);
        assert_eq!(s.entities[0].kind, EntityKind::Imp);
        assert!((s.entities[0].x - 12.5).abs() < 0.05 && (s.entities[0].y - 6.5).abs() < 0.05);
        assert_eq!(s.combo, 2);
        assert_eq!(s.score, 75 + 200);
        // Dos bajas ⇒ el muro retrocede 2.0 celdas desde su posición inicial.
        assert!((s.wall_x - (wall_before - 2.0)).abs() < 1e-3, "wall_x={}", s.wall_x);
    }

    #[test]
    fn dead_barrel_does_not_explode_twice() {
        let mut s = empty_state();
        s.spawn_entity(EntityKind::Barrel, 9.0, 8.0);
        s.spawn_entity(EntityKind::Imp, 14.0, 8.0); // a 5.0 del barril
        s.update(fire_input(), 16);
        // El barril muere con 2 perdigones y se retira; los perdigones 0° y +2°
        // siguen de largo hasta el Imp (a 8 celdas) y le hacen 12 de daño (hp 18).
        assert_eq!(s.entities.len(), 1);
        assert_eq!(s.entities[0].kind, EntityKind::Imp);
        assert_eq!(s.entities[0].hp, 30 - 2 * SHOTGUN_PELLET_DAMAGE);
        assert_eq!(s.kills, 1);
        assert_eq!(s.events.iter().filter(|&&e| e == EV_EXPLOSION).count(), 1);
    }

    #[test]
    fn feedback_timers_decay_to_zero() {
        let mut s = empty_state();
        s.update(fire_input(), 16);
        assert!(s.feedback.flash_ms > 0 && s.feedback.recoil_ms > 0);
        for _ in 0..15 {
            s.update(InputFrame::default(), 16);
        }
        assert_eq!(s.feedback.flash_ms, 0);
        assert_eq!(s.feedback.recoil_ms, 0);
        assert_eq!(s.feedback.hit_marker_ms, 0);
        assert_eq!(s.feedback.hurt_flash_ms, 0);
    }

    #[test]
    fn hurt_sets_flash_and_event_once_per_hit() {
        let mut s = empty_state();
        s.damage_player(10);
        assert_eq!(s.player.hp, MAX_HP - 10);
        assert_eq!(s.feedback.hurt_flash_ms, HURT_FLASH_MS);
        assert_eq!(s.events, vec![EV_HURT]);
        s.events.clear();
        s.feedback.hurt_flash_ms = 0;
        s.damage_player(0);
        assert!(s.events.is_empty());
        assert_eq!(s.feedback.hurt_flash_ms, 0);
    }

    #[test]
    fn particles_fly_expire_and_stop_at_walls() {
        let mut s = empty_state();
        s.spawn_sparks(9.0, 8.0, 40, PK_EMBER);
        assert_eq!(s.particles.len(), 40);
        s.update_particles(16, 0.016);
        assert!(s.particles.iter().any(|p| p.x != 9.0 || p.y != 8.0));
        for _ in 0..30 {
            s.update_particles(16, 0.016);
        }
        assert!(s.particles.is_empty());
    }

    #[test]
    fn game_over_pushes_event() {
        let mut s = empty_state();
        s.player.hp = 3;
        s.damage_player(3);
        s.events.clear();
        s.update(InputFrame::default(), 16);
        assert!(s.game_over);
        assert!(s.events.contains(&EV_GAME_OVER));
    }

    /// Primer paso (centro de la celda siguiente) de un camino BFS hacia la salida.
    fn bfs_next_waypoint(map: &Map, sx: i32, sy: i32) -> (f32, f32) {
        let n = crate::config::MAP_SIZE;
        let goal = (14i32, 8i32);
        let mut dist = [[u32::MAX; crate::config::MAP_SIZE]; crate::config::MAP_SIZE];
        let mut q = std::collections::VecDeque::new();
        dist[goal.1 as usize][goal.0 as usize] = 0;
        q.push_back(goal);
        while let Some((x, y)) = q.pop_front() {
            let d = dist[y as usize][x as usize];
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if !(1..n as i32 - 1).contains(&nx) || !(1..n as i32 - 1).contains(&ny) {
                    continue;
                }
                if map.is_wall(nx, ny) || dist[ny as usize][nx as usize] != u32::MAX {
                    continue;
                }
                dist[ny as usize][nx as usize] = d + 1;
                q.push_back((nx, ny));
            }
        }
        if (sx, sy) == goal {
            return (crate::config::EXIT_X, crate::config::EXIT_Y);
        }
        let mut best = (sx, sy);
        let mut best_d = dist[sy as usize][sx as usize];
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (sx + dx, sy + dy);
            if nx < 0 || ny < 0 || nx >= n as i32 || ny >= n as i32 {
                continue;
            }
            let nd = dist[ny as usize][nx as usize];
            if nd < best_d {
                best_d = nd;
                best = (nx, ny);
            }
        }
        if best == goal {
            (crate::config::EXIT_X, crate::config::EXIT_Y)
        } else if best == (sx, sy) {
            (sx as f32 + 0.5, sy as f32 + 0.5)
        } else {
            (best.0 as f32 + 0.5, best.1 as f32 + 0.5)
        }
    }

    #[test]
    fn bot_aims_fires_and_extracts_through_all_sectors() {
        // Bot determinista tipo jugador: sigue el camino BFS hacia la compuerta y,
        // cuando ve un enemigo a ≤10 celdas, se planta, lo encara y dispara.
        // Prueba de jugabilidad: la run de 5 sectores es completable.
        let mut s = GameState::new(123);
        let mut extracted = false;
        for _ in 0..9000 {
            // Enemigo visible más cercano a distancia de escopeta efectiva (≤6.5 celdas).
            let mut best: Option<(usize, f32)> = None;
            for (i, e) in s.entities.iter().enumerate() {
                if !e.alive {
                    continue;
                }
                let dx = e.x - s.player.x;
                let dy = e.y - s.player.y;
                let d2 = dx * dx + dy * dy;
                if d2 > 42.25 {
                    continue;
                }
                let a = dy.atan2(dx);
                if s.find_target_at(a, SHOTGUN_RANGE, SHOTGUN_HIT_RADIUS_SCALE).is_some()
                    && best.is_none_or(|(_, bd)| d2 < bd)
                {
                    best = Some((i, d2));
                }
            }
            let (angle, move_y, fire) = if let Some((i, _)) = best {
                let e = &s.entities[i];
                ((e.y - s.player.y).atan2(e.x - s.player.x), 0.0, true)
            } else {
                // Sin enemigo cerca: seguir el camino BFS hacia la compuerta disparando
                // si algo cruza la línea de avance.
                let (wx, wy) = bfs_next_waypoint(
                    &s.map,
                    s.player.x.floor() as i32,
                    s.player.y.floor() as i32,
                );
                let angle = (wy - s.player.y).atan2(wx - s.player.x);
                let fire = s
                    .find_target_at(angle, SHOTGUN_RANGE, SHOTGUN_HIT_RADIUS_SCALE)
                    .is_some();
                (angle, 1.0, fire)
            };
            s.player.angle = angle;
            let input = InputFrame {
                move_y,
                fire,
                ..InputFrame::default()
            };
            s.update(input, 16);
            if s.extracted {
                extracted = true;
                break;
            }
            if s.game_over {
                break;
            }
        }
        assert!(
            extracted && !s.game_over,
            "sector={} hp={} kills={} wall={:.2} x={:.2} y={:.2} t={:.1}s",
            s.sector,
            s.player.hp,
            s.kills,
            s.wall_x,
            s.player.x,
            s.player.y,
            s.tick as f32 * 0.016
        );
        assert_eq!(s.sector, crate::config::SECTORS_PER_RUN);
        assert!(s.elapsed_ds() > 0);
    }
}
