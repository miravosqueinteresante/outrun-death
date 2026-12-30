//! Combate automático (auto-fire), feedback del arma y partículas.
//!
//! El arma dispara sola cuando una entidad cruza la línea de mira horizontal
//! (centro de la pantalla); no hay botón de disparo.

use crate::config::{
    EV_SHOT, HIT_MARKER_MS, PARTICLE_SPEED_MAX, PARTICLE_SPEED_MIN, PARTICLE_TTL_MAX_MS,
    PARTICLE_TTL_MIN_MS, SHOT_FLASH_MS, SHOT_RECOIL_MS, SHOTGUN_COOLDOWN_MS, SHOTGUN_DAMAGE,
    SHOTGUN_RANGE,
};
use crate::state::GameState;

/// Chispa/partícula de impacto en coordenadas de mundo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub ttl_ms: u32,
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
}

impl GameState {
    /// Auto-fire + decaimiento de timers de feedback. Se llama una vez por update.
    pub fn update_weapon(&mut self, dt_ms: u32) {
        let feedback = &mut self.feedback;
        feedback.flash_ms = feedback.flash_ms.saturating_sub(dt_ms);
        feedback.recoil_ms = feedback.recoil_ms.saturating_sub(dt_ms);
        feedback.hit_marker_ms = feedback.hit_marker_ms.saturating_sub(dt_ms);
        feedback.hurt_flash_ms = feedback.hurt_flash_ms.saturating_sub(dt_ms);

        if self.player.fire_cooldown_ms > 0 {
            self.player.fire_cooldown_ms = self.player.fire_cooldown_ms.saturating_sub(dt_ms);
        }
        // Solo dispara si hay un enemigo en la línea de mira y el arma está lista.
        if self.player.fire_cooldown_ms > 0 || self.aim_target().is_none() {
            return;
        }

        self.player.fire_cooldown_ms = SHOTGUN_COOLDOWN_MS;
        self.feedback.flash_ms = SHOT_FLASH_MS;
        self.feedback.recoil_ms = SHOT_RECOIL_MS;
        self.events.push(EV_SHOT);
        if self.hitscan(SHOTGUN_RANGE, SHOTGUN_DAMAGE).is_some() {
            self.feedback.hit_marker_ms = HIT_MARKER_MS;
        }
    }

    /// Índice de la entidad más cercana que cruza la línea de mira, si alguna.
    pub fn aim_target(&self) -> Option<usize> {
        self.find_aim_target(SHOTGUN_RANGE)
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

    /// Crea chispas deterministas alrededor de (x, y) usando el PRNG del estado.
    pub fn spawn_sparks(&mut self, x: f32, y: f32, count: u32) {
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
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        EV_EXPLOSION, EV_GAME_OVER, EV_HIT, EV_SHOT, HURT_FLASH_MS, MAX_HP,
        PARTICLE_COUNT_EXPLOSION, PARTICLE_COUNT_HIT,
    };
    use crate::entities::EntityKind;
    use crate::state::{GameState, InputFrame};

    fn state_without_waves() -> GameState {
        let mut s = GameState::new(1);
        s.pending_imps = 0;
        s.pending_eyes = 0;
        s.pending_barrels = 0;
        s
    }

    #[test]
    fn auto_fire_only_when_enemy_crosses_aim_line() {
        let mut s = state_without_waves();
        let imp = s.spawn_entity(EntityKind::Imp, 10.5, 9.5); // 2 celdas fuera del eje
        s.update(InputFrame::default(), 16);
        assert_eq!(s.entities[imp].hp, 30);
        assert_eq!(s.player.fire_cooldown_ms, 0);
        assert!(!s.events.contains(&EV_SHOT));
        assert_eq!(s.feedback.flash_ms, 0);

        // El jugador gira hasta poner al Imp en la línea de mira.
        s.player.angle = (2.0f32).atan2(3.0);
        s.update(InputFrame::default(), 16);
        assert_eq!(s.entities[imp].hp, 30 - SHOTGUN_DAMAGE);
        assert!(s.player.fire_cooldown_ms > 0);
        assert!(s.feedback.flash_ms > 0, "debe activar el fogonazo");
        assert!(s.feedback.recoil_ms > 0, "debe activar el retroceso");
        assert!(s.feedback.hit_marker_ms > 0, "debe activar el hit marker");
        assert!(s.events.contains(&EV_SHOT));
        assert!(s.events.contains(&EV_HIT));
        assert_eq!(s.particles.len(), PARTICLE_COUNT_HIT as usize);
    }

    #[test]
    fn auto_fire_respects_cooldown_and_kills_enemy() {
        let mut s = state_without_waves();
        let imp = s.spawn_entity(EntityKind::Imp, 10.5, 7.5);
        // Primer tick: disparo.
        s.update(InputFrame::default(), 16);
        assert_eq!(s.entities[imp].hp, 18);
        // En cooldown (264 ms restantes) no vuelve a disparar.
        for _ in 0..15 {
            s.update(InputFrame::default(), 16);
        }
        assert_eq!(s.entities[imp].hp, 18);
        // A los 280 ms totales vuelve a disparar.
        for _ in 0..3 {
            s.update(InputFrame::default(), 16);
        }
        assert_eq!(s.entities[imp].hp, 6);
        // Tercer disparo: baja, combo, score y orbe.
        for _ in 0..18 {
            s.update(InputFrame::default(), 16);
        }
        assert!(s.entities.is_empty());
        assert_eq!(s.kills, 1);
        assert_eq!(s.combo, 1);
        assert_eq!(s.score, 100);
        assert_eq!(s.orbs.len(), 1);
    }

    #[test]
    fn auto_fire_shoots_barrels_and_explodes_them() {
        let mut s = state_without_waves();
        let barrel = s.spawn_entity(EntityKind::Barrel, 9.5, 7.5);
        let _imp = s.spawn_entity(EntityKind::Imp, 10.5, 7.5); // a 1.0 del barril
        s.update(InputFrame::default(), 16);
        // El barril detona y se limpia; el Imp (que avanzó 0.037 hacia el jugador)
        // queda a 0.963 del barril → ceil(45*(1-0.963/2.5)) = 28 de daño → 2 hp.
        assert_eq!(barrel, 0);
        assert!(s.entities.iter().all(|e| e.kind != EntityKind::Barrel));
        assert_eq!(s.entities.len(), 1);
        assert_eq!(s.entities[0].kind, EntityKind::Imp);
        assert_eq!(s.entities[0].hp, 2);
        assert!(s.events.contains(&EV_EXPLOSION));
        assert!(s.particles.len() >= PARTICLE_COUNT_EXPLOSION as usize);
        assert!(s.feedback.hit_marker_ms > 0);
    }

    #[test]
    fn feedback_timers_decay_to_zero() {
        let mut s = state_without_waves();
        s.spawn_entity(EntityKind::Imp, 10.5, 7.5);
        s.update(InputFrame::default(), 16);
        assert!(s.feedback.flash_ms > 0 && s.feedback.recoil_ms > 0);
        // 300 ms sin objetivos en la mira (el Imp murió o se aparta): todo a cero.
        s.entities.clear();
        for _ in 0..20 {
            s.update(InputFrame::default(), 16);
        }
        assert_eq!(s.feedback.flash_ms, 0);
        assert_eq!(s.feedback.recoil_ms, 0);
        assert_eq!(s.feedback.hit_marker_ms, 0);
        assert_eq!(s.feedback.hurt_flash_ms, 0);
        assert!(s.particles.is_empty(), "las chispas deben expirar");
    }

    #[test]
    fn hurt_sets_flash_and_event_once_per_hit() {
        let mut s = state_without_waves();
        s.damage_player(10);
        assert_eq!(s.player.hp, MAX_HP - 10);
        assert_eq!(s.feedback.hurt_flash_ms, HURT_FLASH_MS);
        assert_eq!(s.events, vec![crate::config::EV_HURT]);
        // Daño 0 no genera evento ni flash.
        s.events.clear();
        s.feedback.hurt_flash_ms = 0;
        s.damage_player(0);
        assert!(s.events.is_empty());
        assert_eq!(s.feedback.hurt_flash_ms, 0);
    }

    #[test]
    fn particles_fly_expire_and_stop_at_walls() {
        let mut s = state_without_waves();
        s.spawn_sparks(7.5, 7.5, 40);
        assert_eq!(s.particles.len(), 40);
        // Avanzan y expiran en <= PARTICLE_TTL_MAX_MS.
        s.update_particles(16, 0.016);
        let moved = s.particles.iter().any(|p| p.x != 7.5 || p.y != 7.5);
        assert!(moved);
        for _ in 0..30 {
            s.update_particles(16, 0.016);
        }
        assert!(s.particles.is_empty());
    }

    #[test]
    fn game_over_pushes_event() {
        let mut s = state_without_waves();
        s.player.hp = 3;
        s.damage_player(3);
        s.events.clear();
        s.update(InputFrame::default(), 16);
        assert!(s.game_over);
        assert!(s.events.contains(&EV_GAME_OVER));
    }

    #[test]
    fn aim_bot_clears_first_wave_and_reaches_wave_two() {
        // Bot simple: apunta al enemigo vivo más cercano; el auto-fire hace el resto.
        // Prueba de jugabilidad: una run completa de la oleada 1 es posible.
        let mut s = GameState::new(123);
        let mut reached_wave_two = false;
        for _ in 0..8000 {
            let mut nearest: Option<(f32, f32, f32)> = None;
            for e in &s.entities {
                if !e.alive {
                    continue;
                }
                let dx = e.x - s.player.x;
                let dy = e.y - s.player.y;
                let d2 = dx * dx + dy * dy;
                if nearest.is_none_or(|(bd, _, _)| d2 < bd) {
                    nearest = Some((d2, dx, dy));
                }
            }
            if let Some((_, dx, dy)) = nearest {
                s.player.angle = dy.atan2(dx);
            }
            // El bot también se desplaza en strafe para ganar línea de visión
            // sobre enemigos ocultos tras las columnas de cobertura.
            let input = InputFrame {
                move_x: 0.6,
                move_y: 0.0,
                ..InputFrame::default()
            };
            s.update(input, 16);
            if s.wave >= 2 {
                reached_wave_two = true;
                break;
            }
            if s.game_over {
                break;
            }
        }
        assert!(
            reached_wave_two,
            "bot no superó la oleada 1: wave={} game_over={} kills={} hp={}",
            s.wave, s.game_over, s.kills, s.player.hp
        );
        assert!(!s.game_over);
        assert!(s.kills >= 4);
        assert!(s.score > 0);
    }
}
