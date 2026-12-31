//! Máquina de estados determinista del juego (v0.2 «Fuga con muro de muerte»).

use crate::combat::{Particle, WeaponFeedback};
use crate::config::{
    DEATH_KILLED, DEATH_NONE, MAX_HP, MAX_TURN_PER_FRAME, MOVE_SPEED, PLAYER_RADIUS, START_X,
    START_Y, WALL_GRACE_MS, WALL_START_X,
};
use crate::entities::{Entity, Projectile};
use crate::map::{move_with_slide, Map};
use crate::sectors::{Orb, SECTOR_TEMPLATES};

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
    /// Botón FIRE mantenido pulsado: dispara si el arma está lista.
    pub fire: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    /// Ángulo en radianes; 0 = mirando al este (+X); crece hacia el sur (+Y).
    pub angle: f32,
    pub hp: i32,
    /// Milisegundos restantes hasta poder volver a disparar (bombeo de la escopeta).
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
    /// Sector actual (1..=SECTORS_PER_RUN).
    pub sector: u32,
    /// Plano del muro de muerte (avanza hacia +X; retrocede con cada baja).
    pub wall_x: f32,
    /// Gracia restante antes de que el muro empiece a avanzar (ms).
    pub wall_grace_ms: u32,
    /// Tiempo de run acumulado (ms); se congela al terminar.
    pub run_time_ms: u64,
    /// Bajas encadenadas en la ventana de combo (multiplicador = combo, mín 1).
    pub combo: u32,
    pub combo_timer_ms: u32,
    pub score: u32,
    pub kills: u32,
    /// `true` cuando el jugador muere (daño o muro); la simulación queda congelada.
    pub game_over: bool,
    /// `true` cuando se alcanza la salida del último sector (victoria).
    pub extracted: bool,
    /// Causa de la derrota (`DEATH_*`): para la pantalla de GAME OVER.
    pub death_cause: u8,
    pub rng: u32,
}

impl GameState {
    pub fn new(seed: u32) -> Self {
        let mut state = Self {
            tick: 0,
            map: Map::from_rows(&SECTOR_TEMPLATES[0].rows),
            player: Player {
                x: START_X,
                y: START_Y,
                angle: 0.0,
                hp: MAX_HP,
                fire_cooldown_ms: 0,
            },
            entities: Vec::new(),
            projectiles: Vec::new(),
            orbs: Vec::new(),
            particles: Vec::new(),
            feedback: WeaponFeedback::default(),
            events: Vec::new(),
            sector: 1,
            wall_x: WALL_START_X,
            wall_grace_ms: WALL_GRACE_MS,
            run_time_ms: 0,
            combo: 0,
            combo_timer_ms: 0,
            score: 0,
            kills: 0,
            game_over: false,
            extracted: false,
            death_cause: DEATH_NONE,
            rng: if seed == 0 { 0x9E37_79B9 } else { seed },
        };
        state.load_sector(1);
        state
    }

    /// `true` si la run terminó (muerte o extracción); la simulación está congelada.
    #[inline]
    pub fn is_finished(&self) -> bool {
        self.game_over || self.extracted
    }

    /// Avanza la simulación exactamente `dt_ms` milisegundos.
    pub fn update(&mut self, input: InputFrame, dt_ms: u32) {
        self.tick += 1;
        if self.is_finished() || dt_ms == 0 {
            return;
        }
        // Los eventos son salida de este frame: se regeneran en cada update.
        self.events.clear();
        let dt = dt_ms as f32 / 1000.0;

        // Giro horizontal (sin eje vertical): `turn` ya es el delta en radianes del frame.
        let turn = input.turn.clamp(-MAX_TURN_PER_FRAME, MAX_TURN_PER_FRAME);
        self.player.angle = (self.player.angle + turn).rem_euclid(std::f32::consts::TAU);

        // Vector de movimiento en coordenadas de mundo (adelante + strafe), normalizado.
        let (fx, fy) = (self.player.angle.cos(), self.player.angle.sin());
        let (rx, ry) = (-self.player.angle.sin(), self.player.angle.cos());
        let mut world_x = fx * input.move_y.clamp(-1.0, 1.0) + rx * input.move_x.clamp(-1.0, 1.0);
        let mut world_y = fy * input.move_y.clamp(-1.0, 1.0) + ry * input.move_x.clamp(-1.0, 1.0);
        let len = (world_x * world_x + world_y * world_y).sqrt();
        if len > 1.0 {
            world_x /= len;
            world_y /= len;
        }
        let dist = MOVE_SPEED * dt;
        self.move_player(world_x * dist, world_y * dist);

        // Run: tiempo, salida (gana al muro) y avance del muro de muerte.
        if self.update_run(dt_ms) {
            return;
        }

        // Entidades, proyectiles, arma manual, partículas, orbes, combo y limpieza.
        self.update_entities(dt_ms, dt);
        self.update_projectiles(dt_ms, dt);
        self.update_weapon(input.fire, dt_ms);
        self.update_particles(dt_ms, dt);
        self.update_orbs();
        self.update_combo(dt_ms);
        self.cleanup_dead();
        if self.player.hp <= 0 {
            self.record_death(DEATH_KILLED);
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

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn new_state_starts_clean() {
        let s = GameState::new(42);
        assert_eq!(s.tick, 0);
        assert_eq!(s.sector, 1);
        assert_eq!(s.combo, 0);
        assert_eq!(s.score, 0);
        assert_eq!(s.kills, 0);
        assert_eq!(s.player.hp, MAX_HP);
        assert_eq!((s.player.x, s.player.y), (START_X, START_Y));
        assert_eq!(s.player.angle, 0.0);
        assert_eq!(s.player.fire_cooldown_ms, 0);
        assert!(!s.game_over && !s.extracted);
        assert_eq!(s.death_cause, DEATH_NONE);
        assert_eq!(s.elapsed_ds(), 0);
        assert_eq!(s.wall_grace_ms, crate::config::WALL_GRACE_MS);
    }

    #[test]
    fn update_is_deterministic() {
        let mut a = GameState::new(1234);
        let mut b = GameState::new(1234);
        for i in 0..300u32 {
            let input = InputFrame {
                move_x: ((i % 7) as f32 - 3.0) * 0.25,
                move_y: 0.6,
                turn: if i % 50 < 25 { 0.05 } else { -0.03 },
                fire: i % 9 == 0,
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
        assert!(approx(s.player.angle, 0.4));

        let before = s.player.angle;
        s.update(
            InputFrame {
                turn: 100.0,
                ..InputFrame::default()
            },
            16,
        );
        assert!(approx(s.player.angle, before + MAX_TURN_PER_FRAME));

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
        // Jugador en el pasillo superior (fila 1), contra la pared norte.
        s.player.x = 8.0;
        s.player.y = 1.25;
        s.player.angle = -std::f32::consts::FRAC_PI_2; // mirando al norte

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
        assert!(approx(s.player.x, 8.0));

        // En diagonal contra la pared: se desliza por el eje libre (+X).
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
