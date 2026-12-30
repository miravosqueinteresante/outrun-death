//! Máquina de estados determinista del juego.

use crate::config::MAX_HP;
use crate::map::Map;

/// Entrada normalizada que llega desde la capa Android.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputFrame {
    /// Movimiento lateral/strafe (-1..1).
    pub move_x: f32,
    /// Movimiento adelante/atrás (-1..1).
    pub move_y: f32,
    /// Giro horizontal del frame (radianes).
    pub turn: f32,
    /// Solicitud de dash.
    pub dash: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    /// Ángulo en radianes; 0 = mirando al este (+X).
    pub angle: f32,
    pub hp: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameState {
    pub tick: u64,
    pub map: Map,
    pub player: Player,
    pub wave: u32,
    pub combo: u32,
    pub combo_timer_ms: u32,
    pub score: u32,
    pub rng: u32,
}

impl GameState {
    pub fn new(seed: u32) -> Self {
        let map = Map::arena();
        let (x, y) = map.spawn();
        Self {
            tick: 0,
            map,
            player: Player {
                x,
                y,
                angle: 0.0,
                hp: MAX_HP,
            },
            wave: 1,
            combo: 0,
            combo_timer_ms: 0,
            score: 0,
            rng: if seed == 0 { 0x9E37_79B9 } else { seed },
        }
    }

    /// Avanza la simulación exactamente `dt_ms` milisegundos.
    /// El movimiento, colisiones y combate se implementan en Tasks 6+.
    pub fn update(&mut self, _input: InputFrame, _dt_ms: u32) {
        self.tick += 1;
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
    use crate::config::COMBO_TIMEOUT_MS;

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
        assert_eq!(COMBO_TIMEOUT_MS, 3000);
    }

    #[test]
    fn update_is_deterministic() {
        let mut a = GameState::new(1234);
        let mut b = GameState::new(1234);
        let input = InputFrame {
            move_y: 1.0,
            turn: 0.1,
            ..InputFrame::default()
        };
        for _ in 0..100 {
            a.update(input, 16);
            b.update(input, 16);
        }
        assert_eq!(a, b);
        assert_eq!(a.tick, 100);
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
