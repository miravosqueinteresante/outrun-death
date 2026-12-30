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

/// Giro máximo por frame (radianes): ~28° a 60 fps, salvaguarda ante saltos de input.
pub const MAX_TURN_PER_FRAME: f32 = 0.5;

/// Dash: multiplicador de velocidad, duración y cooldown.
pub const DASH_SPEED: f32 = 9.0;
pub const DASH_DURATION_MS: u32 = 130;
pub const DASH_COOLDOWN_MS: u32 = 900;

/// Vida máxima del jugador.
pub const MAX_HP: i32 = 100;

/// Tiempo máximo sin bajas antes de resetear el combo.
pub const COMBO_TIMEOUT_MS: u32 = 3000;

// --- Entidades -----------------------------------------------------------------

/// Imp (rojo): persigue al jugador en línea recta y ataca al contacto.
pub const IMP_HP: i32 = 30;
pub const IMP_SPEED: f32 = 2.3;
pub const IMP_RADIUS: f32 = 0.32;
pub const IMP_DAMAGE: i32 = 12;
/// Distancia centro-a-centro a la que el Imp golpea (radios + margen).
pub const IMP_ATTACK_RANGE: f32 = 0.62;
pub const IMP_ATTACK_COOLDOWN_MS: u32 = 700;

/// Ojo / Torreta (amarillo): estático, dispara proyectiles lentos con línea de visión.
pub const EYE_HP: i32 = 20;
pub const EYE_RADIUS: f32 = 0.34;
pub const EYE_FIRE_INTERVAL_MS: u32 = 2200;
/// Reintento tras fallar la línea de visión.
pub const EYE_RETRY_MS: u32 = 250;
pub const EYE_INITIAL_DELAY_MIN_MS: u32 = 800;
pub const EYE_INITIAL_DELAY_SPAN_MS: u32 = 1200;

/// Proyectiles del Ojo.
pub const EYE_PROJECTILE_SPEED: f32 = 2.2;
pub const EYE_PROJECTILE_DAMAGE: i32 = 8;
pub const PROJECTILE_RADIUS: f32 = 0.14;
pub const PROJECTILE_TTL_MS: u32 = 6000;

/// Barril explosivo (naranja): estático; detona por AoE al morir.
pub const BARREL_HP: i32 = 10;
pub const BARREL_RADIUS: f32 = 0.32;
pub const BARREL_EXPLOSION_RADIUS: f32 = 2.5;
pub const BARREL_EXPLOSION_DAMAGE: i32 = 45;

/// Milisegundos que una entidad se ve en blanco tras recibir daño.
pub const HIT_FLASH_MS: u32 = 90;

/// Escopeta (hitscan): alcance máximo y daño por disparo (para Task 12).
pub const SHOTGUN_RANGE: f32 = 24.0;
pub const SHOTGUN_DAMAGE: i32 = 12;

// --- Oleadas, combo, score y orbes ----------------------------------------------

/// Intervalo entre spawns dentro de una oleada.
pub const SPAWN_INTERVAL_MS: u32 = 650;
/// Pausa inicial de la oleada antes del primer spawn.
pub const WAVE_FIRST_SPAWN_DELAY_MS: u32 = 600;
/// Intermisión al despejar una oleada antes de la siguiente.
pub const WAVE_INTERMISSION_MS: u32 = 1500;
/// Distancia mínima al jugador para elegir celda de spawn.
pub const MIN_SPAWN_DISTANCE: f32 = 3.5;
/// Intentos de rejection sampling para encontrar celda libre.
pub const SPAWN_ATTEMPTS: u32 = 64;

/// Curación de cada orbe de energía.
pub const ORB_HEAL: i32 = 8;
/// Radio visual del orbe (celdas).
pub const ORB_WORLD_SIZE: f32 = 0.30;
/// Distancia de recogida centro-a-centro.
pub const ORB_PICKUP_RADIUS: f32 = 0.55;

/// Puntos base por tipo de baja (se multiplican por el combo actual).
pub const SCORE_IMP: u32 = 100;
pub const SCORE_EYE: u32 = 150;
pub const SCORE_BARREL: u32 = 75;
