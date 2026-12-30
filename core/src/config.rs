//! Constantes de balance y configuración del juego.

/// Lado de la arena en celdas (16x16).
pub const MAP_SIZE: usize = 16;

/// Resolución interna del framebuffer (16:9). Se escala en Android.
pub const VIEW_W: u32 = 320;
pub const VIEW_H: u32 = 180;

/// Campo de visión horizontal en radianes (60°).
pub const FOV: f32 = std::f32::consts::FRAC_PI_3;

/// Radio de colisión del jugador en celdas.
pub const PLAYER_RADIUS: f32 = 0.25;

/// Velocidad de movimiento (celdas/segundo).
pub const MOVE_SPEED: f32 = 3.2;

/// Velocidad de giro (radianes/segundo).
pub const TURN_SPEED: f32 = 2.6;

/// Dash: multiplicador de velocidad, duración y cooldown.
pub const DASH_SPEED: f32 = 9.0;
pub const DASH_DURATION_MS: u32 = 130;
pub const DASH_COOLDOWN_MS: u32 = 900;

/// Vida máxima del jugador.
pub const MAX_HP: i32 = 100;

/// Tiempo máximo sin bajas antes de resetear el combo.
pub const COMBO_TIMEOUT_MS: u32 = 3000;
