//! Máquina de estados determinista del juego.

use crate::combat::{Particle, WeaponFeedback};
use crate::config::{
    DASH_COOLDOWN_MS, DASH_DURATION_MS, DASH_SPEED, EV_DASH, EV_GAME_OVER, MAX_HP,
    MAX_TURN_PER_FRAME, MOVE_SPEED, PLAYER_RADIUS,
};
use crate::entities::{Entity, Projectile};
use crate::map::{move_with_slide, Map};
use crate::waves::Orb;

/// Entrada normalizada que llega desde la capa Android.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputFrame {
    /// Strafe lateral (-1..1): +1 = derecha.
    pub move_x: f32,
    /// Movimiento adelante/atrás (-1..1): +1 = adelante.
    pub move_y: f32,
    /// Giro horizontal de este frame en radianes: positivo = girar a la derecha.
    /// Se limita a `MAX_TURN_PER_FRAME` por frame.
    pub turn: f32,
    /// Solicitud de dash.
    pub dash: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    /// Ángulo en radianes; 0 = mirando al este (+X); crece hacia el sur (+Y).
    pub angle: f32,
    pub hp: i32,
    /// Milisegundos restantes de dash activo.
    pub dash_timer_ms: u32,
    /// Milisegundos restantes hasta poder volver a usar dash.
    pub dash_cooldown_ms: u32,
    /// Dirección fijada al iniciar el dash (vector unitario).
    pub dash_dx: f32,
    pub dash_dy: f32,
    /// Milisegundos restantes hasta el próximo disparo automático.
    pub fire_cooldown_ms: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameState {
    pub tick: u64,
    pub map: Map,
    pub player: Player,
    pub entities: Vec<Entity>,
    pub projectiles: Vec<Projectile>,
    pub orbs: Vec<Orb>,
    pub particles: Vec<Particle>,
    /// Timers de feedback del arma/jugador para el render de Android.
    pub feedback: WeaponFeedback,
    /// Cola de eventos del frame (códigos `EV_*`); la drena la capa Android.
    pub events: Vec<u8>,
    pub wave: u32,
    /// Bajas encadenadas en la ventana de combo (multiplicador = combo, mín 1).
    pub combo: u32,
    pub combo_timer_ms: u32,
    pub score: u32,
    pub kills: u32,
    /// Enemigos de la oleada pendientes de aparecer.
    pub pending_imps: u32,
    pub pending_eyes: u32,
    pub pending_barrels: u32,
    pub spawn_timer_ms: u32,
    pub wave_intermission_ms: u32,
    /// `true` cuando el jugador llegó a 0 HP; la simulación queda congelada.
    pub game_over: bool,
    pub rng: u32,
}

impl GameState {
    pub fn new(seed: u32) -> Self {
        let map = Map::arena();
        let (x, y) = map.spawn();
        let mut state = Self {
            tick: 0,
            map,
            player: Player {
                x,
                y,
                angle: 0.0,
                hp: MAX_HP,
                dash_timer_ms: 0,
                dash_cooldown_ms: 0,
                dash_dx: 0.0,
                dash_dy: 0.0,
                fire_cooldown_ms: 0,
            },
            entities: Vec::new(),
            projectiles: Vec::new(),
            orbs: Vec::new(),
            particles: Vec::new(),
            feedback: WeaponFeedback::default(),
            events: Vec::new(),
            wave: 1,
            combo: 0,
            combo_timer_ms: 0,
            score: 0,
            kills: 0,
            pending_imps: 0,
            pending_eyes: 0,
            pending_barrels: 0,
            spawn_timer_ms: 0,
            wave_intermission_ms: 0,
            game_over: false,
            rng: if seed == 0 { 0x9E37_79B9 } else { seed },
        };
        state.setup_wave();
        state
    }

    /// Avanza la simulación exactamente `dt_ms` milisegundos.
    pub fn update(&mut self, input: InputFrame, dt_ms: u32) {
        self.tick += 1;
        if self.game_over || dt_ms == 0 {
            return;
        }
        // Los eventos son salida de este frame: se regeneran en cada update.
        self.events.clear();
        let dt = dt_ms as f32 / 1000.0;

        // Giro horizontal (sin eje vertical): `turn` ya es el delta en radianes del frame.
        let turn = input.turn.clamp(-MAX_TURN_PER_FRAME, MAX_TURN_PER_FRAME);
        self.player.angle = (self.player.angle + turn).rem_euclid(std::f32::consts::TAU);

        // Vector de movimiento en coordenadas de mundo.
        let (fx, fy) = (self.player.angle.cos(), self.player.angle.sin());
        let (rx, ry) = (-self.player.angle.sin(), self.player.angle.cos());
        let mut world_x = fx * input.move_y.clamp(-1.0, 1.0) + rx * input.move_x.clamp(-1.0, 1.0);
        let mut world_y = fy * input.move_y.clamp(-1.0, 1.0) + ry * input.move_x.clamp(-1.0, 1.0);
        let len = (world_x * world_x + world_y * world_y).sqrt();
        if len > 1.0 {
            world_x /= len;
            world_y /= len;
        }

        // Cooldown de dash.
        if self.player.dash_cooldown_ms > 0 {
            self.player.dash_cooldown_ms =
                self.player.dash_cooldown_ms.saturating_sub(dt_ms);
        }

        // Inicio de dash: en la dirección de movimiento o, si no hay input, hacia adelante.
        if input.dash && self.player.dash_timer_ms == 0 && self.player.dash_cooldown_ms == 0 {
            let (dx, dy) = if len > 1e-4 {
                (world_x / len, world_y / len)
            } else {
                (fx, fy)
            };
            self.player.dash_dx = dx;
            self.player.dash_dy = dy;
            self.player.dash_timer_ms = DASH_DURATION_MS;
            self.player.dash_cooldown_ms = DASH_COOLDOWN_MS;
            self.events.push(EV_DASH);
        }

        if self.player.dash_timer_ms > 0 {
            let step_ms = self.player.dash_timer_ms.min(dt_ms);
            let dist = DASH_SPEED * (step_ms as f32 / 1000.0);
            self.move_player(self.player.dash_dx * dist, self.player.dash_dy * dist);
            self.player.dash_timer_ms = self.player.dash_timer_ms.saturating_sub(dt_ms);
        } else {
            let dist = MOVE_SPEED * dt;
            self.move_player(world_x * dist, world_y * dist);
        }

        // Oleadas, entidades, proyectiles, arma, partículas, orbes, combo y limpieza.
        self.update_waves(dt_ms);
        self.update_entities(dt_ms, dt);
        self.update_projectiles(dt_ms, dt);
        self.update_weapon(dt_ms);
        self.update_particles(dt_ms, dt);
        self.update_orbs();
        self.update_combo(dt_ms);
        self.cleanup_dead();
        if self.player.hp <= 0 {
            self.game_over = true;
            self.events.push(EV_GAME_OVER);
        }
    }

    /// Movimiento con colisión círculo-vs-celda, separado por eje para permitir deslizamiento.
    fn move_player(&mut self, dx: f32, dy: f32) {
        let (nx, ny) = move_with_slide(
            &self.map,
            self.player.x,
            self.player.y,
            PLAYER_RADIUS,
            dx,
            dy,
        );
        self.player.x = nx;
        self.player.y = ny;
    }

    /// PRNG xorshift32 determinista (misma semilla => misma secuencia).
    pub fn next_rng(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{COMBO_TIMEOUT_MS, MAX_TURN_PER_FRAME, PLAYER_RADIUS};

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn new_state_starts_clean() {
        let s = GameState::new(42);
        assert_eq!(s.tick, 0);
        assert_eq!(s.wave, 1);
        assert_eq!(s.combo, 0);
        assert_eq!(s.score, 0);
        assert_eq!(s.player.hp, MAX_HP);
        assert_eq!((s.player.x, s.player.y), (7.5, 7.5));
        assert_eq!(s.player.angle, 0.0);
        assert_eq!(s.player.dash_timer_ms, 0);
        assert_eq!(s.player.dash_cooldown_ms, 0);
        assert!(s.entities.is_empty());
        assert!(s.projectiles.is_empty());
        assert_eq!(COMBO_TIMEOUT_MS, 3000);
    }

    #[test]
    fn update_is_deterministic() {
        let mut a = GameState::new(1234);
        let mut b = GameState::new(1234);
        for i in 0..300u32 {
            let input = InputFrame {
                move_x: ((i % 7) as f32 - 3.0) * 0.25,
                move_y: 1.0,
                turn: if i % 50 < 25 { 0.05 } else { -0.03 },
                dash: i % 90 == 0,
            };
            a.update(input, 16);
            b.update(input, 16);
        }
        assert_eq!(a, b);
        assert_eq!(a.tick, 300);
    }

    #[test]
    fn moving_forward_moves_along_facing_direction() {
        let mut s = GameState::new(1);
        let start_x = s.player.x;
        let start_y = s.player.y;
        for _ in 0..10 {
            s.update(
                InputFrame {
                    move_y: 1.0,
                    ..InputFrame::default()
                },
                16,
            );
        }
        // 160 ms a 3.2 celdas/s = 0.512 celdas hacia el este.
        assert!(approx(s.player.x, start_x + 0.512));
        assert!(approx(s.player.y, start_y));
    }

    #[test]
    fn strafe_moves_perpendicular_to_facing() {
        let mut s = GameState::new(1);
        let start_x = s.player.x;
        let start_y = s.player.y;
        for _ in 0..10 {
            s.update(
                InputFrame {
                    move_x: 1.0,
                    ..InputFrame::default()
                },
                16,
            );
        }
        // Mirando al este (+X), derecha = +Y (sur).
        assert!(approx(s.player.x, start_x));
        assert!(approx(s.player.y, start_y + 0.512));
    }

    #[test]
    fn diagonal_movement_is_normalized() {
        let mut s = GameState::new(1);
        let (x0, y0) = (s.player.x, s.player.y);
        for _ in 0..10 {
            s.update(
                InputFrame {
                    move_x: 1.0,
                    move_y: 1.0,
                    ..InputFrame::default()
                },
                16,
            );
        }
        let dist = ((s.player.x - x0).powi(2) + (s.player.y - y0).powi(2)).sqrt();
        assert!(approx(dist, 0.512));
    }

    #[test]
    fn turning_applies_radian_delta_clamped_and_wraps() {
        let mut s = GameState::new(1);
        for _ in 0..10 {
            s.update(
                InputFrame {
                    turn: 0.04,
                    ..InputFrame::default()
                },
                16,
            );
        }
        // 10 ticks * 0.04 rad = 0.4 rad.
        assert!(approx(s.player.angle, 0.4));

        // Un delta desmedido se limita a MAX_TURN_PER_FRAME.
        let before = s.player.angle;
        s.update(
            InputFrame {
                turn: 100.0,
                ..InputFrame::default()
            },
            16,
        );
        assert!(approx(s.player.angle, before + MAX_TURN_PER_FRAME));

        // Girar mucho tiempo mantiene el ángulo en [0, TAU).
        for _ in 0..200 {
            s.update(
                InputFrame {
                    turn: 0.3,
                    ..InputFrame::default()
                },
                16,
            );
        }
        assert!(s.player.angle >= 0.0 && s.player.angle < std::f32::consts::TAU);
    }

    #[test]
    fn walls_block_movement_and_allow_sliding() {
        let mut s = GameState::new(1);
        // Mirando al norte (-Y), pegado a la pared superior (fila 0).
        s.player.x = 2.0;
        s.player.y = 1.25;
        s.player.angle = -std::f32::consts::FRAC_PI_2;

        // Avanzar contra la pared: no debe atravesarla.
        for _ in 0..30 {
            s.update(
                InputFrame {
                    move_y: 1.0,
                    ..InputFrame::default()
                },
                16,
            );
        }
        assert!(s.player.y >= 1.0 + PLAYER_RADIUS - 1e-3);
        assert!(approx(s.player.x, 2.0));

        // Avanzar en diagonal contra la pared: se desliza por el eje libre (+X).
        let x_before = s.player.x;
        for _ in 0..10 {
            s.update(
                InputFrame {
                    move_x: 1.0,
                    move_y: 1.0,
                    ..InputFrame::default()
                },
                16,
            );
        }
        assert!(s.player.x > x_before + 0.2);
        assert!(s.player.y >= 1.0 + PLAYER_RADIUS - 1e-3);
    }

    #[test]
    fn dash_has_cooldown_and_expected_distance() {
        let mut s = GameState::new(1);
        let start_x = s.player.x;

        // Disparar dash (primer tick de 16 ms).
        s.update(
            InputFrame {
                dash: true,
                ..InputFrame::default()
            },
            16,
        );
        assert!(s.player.dash_cooldown_ms > 0);

        // Mantener durante 160 ms totales: el dash dura 130 ms y recorre 9 * 0.13 = 1.17.
        for _ in 0..9 {
            s.update(InputFrame::default(), 16);
        }
        assert!(approx(s.player.x - start_x, DASH_SPEED * DASH_DURATION_MS as f32 / 1000.0));

        // Un segundo dash inmediato es ignorado mientras el cooldown siga activo.
        let x_after_dash = s.player.x;
        s.update(
            InputFrame {
                dash: true,
                ..InputFrame::default()
            },
            16,
        );
        assert!(approx(s.player.x, x_after_dash));
        assert!(s.player.dash_cooldown_ms > 0);

        // Pasado el cooldown, el dash vuelve a estar disponible.
        for _ in 0..60 {
            s.update(InputFrame::default(), 16);
        }
        assert_eq!(s.player.dash_cooldown_ms, 0);
        let x_before_second = s.player.x;
        s.update(
            InputFrame {
                dash: true,
                ..InputFrame::default()
            },
            16,
        );
        assert!(s.player.x > x_before_second);
    }

    #[test]
    fn dash_uses_movement_direction_when_present() {
        let mut s = GameState::new(1);
        let (x0, y0) = (s.player.x, s.player.y);
        // Mirando al este, strafe a la derecha (+Y) + dash => se mueve en +Y.
        for _ in 0..10 {
            s.update(
                InputFrame {
                    move_x: 1.0,
                    dash: true,
                    ..InputFrame::default()
                },
                16,
            );
            // solo el primer tick dispara el dash; los demás no deben alterar dirección
            if s.player.dash_timer_ms == 0 && s.tick > 1 {
                break;
            }
        }
        assert!(s.player.y > y0 + 0.5);
        assert!(approx(s.player.x, x0));
    }

    #[test]
    fn dash_cannot_cross_walls() {
        let mut s = GameState::new(1);
        s.player.x = 2.0;
        s.player.y = 1.25;
        s.player.angle = -std::f32::consts::FRAC_PI_2;
        for _ in 0..10 {
            s.update(
                InputFrame {
                    move_y: 1.0,
                    dash: true,
                    ..InputFrame::default()
                },
                16,
            );
        }
        assert!(s.player.y >= 1.0 + PLAYER_RADIUS - 1e-3);
    }

    #[test]
    fn rng_is_deterministic_and_not_stuck() {
        let mut a = GameState::new(7);
        let mut b = GameState::new(7);
        let seq_a: Vec<u32> = (0..8).map(|_| a.next_rng()).collect();
        let seq_b: Vec<u32> = (0..8).map(|_| b.next_rng()).collect();
        assert_eq!(seq_a, seq_b);
        assert!(seq_a.windows(2).any(|w| w[0] != w[1]));
        assert_ne!(GameState::new(0).rng, 0);
    }
}
