//! Constantes de balance y configuración — Outrun Death v0.3 «Fuga armada legible».

/// Lado del mapa en celdas (16×16 por sector).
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

/// Vida máxima del jugador.
pub const MAX_HP: i32 = 100;

// --- Run y sectores ------------------------------------------------------------

/// Sectores por run (A → B). Tras el último se extrae.
pub const SECTORS_PER_RUN: u32 = 5;
/// Entrada de cada sector (oeste, fila 8 centrada, mirando al este).
pub const START_X: f32 = 2.5;
pub const START_Y: f32 = 8.5;
/// Zona de salida (frente a la compuerta del este, misma fila que la entrada).
pub const EXIT_X: f32 = 14.5;
pub const EXIT_Y: f32 = 8.5;
pub const EXIT_RADIUS: f32 = 0.65;

// --- Muro de muerte ------------------------------------------------------------

/// Posición inicial del muro al empezar un sector (detrás del jugador).
pub const WALL_START_X: f32 = 0.4;
/// Límite inferior al que puede retroceder empujado por bajas.
pub const WALL_MIN_X: f32 = -2.0;
/// Gracia al cargar un sector: el muro no avanza durante este tiempo.
pub const WALL_GRACE_MS: u32 = 2500;
/// Velocidad base (celdas/s); crece por sector (0,55 → 0,95 en 5 sectores).
pub const WALL_BASE_SPEED: f32 = 0.55;
pub const WALL_SPEED_PER_SECTOR: f32 = 0.10;
/// Retroceso del muro por cada baja (celdas).
pub const WALL_KILL_PUSHBACK: f32 = 1.0;
/// El muro quema al jugador cuando `wall_x >= player.x - WALL_KILL_MARGIN`.
pub const WALL_KILL_MARGIN: f32 = 0.15;

// --- Tiles del mapa ------------------------------------------------------------

pub const TILE_FLOOR: u8 = 0;
pub const TILE_PANEL: u8 = 1;
pub const TILE_BRICK: u8 = 2;
pub const TILE_HAZARD: u8 = 3;
pub const TILE_GATE: u8 = 4;
pub const TILE_COUNT: usize = 5;

// --- Entidades -----------------------------------------------------------------

/// Imp (rojo): persigue al jugador en línea recta y ataca al contacto.
pub const IMP_HP: i32 = 30;
pub const IMP_SPEED: f32 = 2.3;
pub const IMP_RADIUS: f32 = 0.32;
pub const IMP_DAMAGE: i32 = 12;
/// Distancia centro-a-centro a la que el Imp golpea (radios + margen).
pub const IMP_ATTACK_RANGE: f32 = 0.62;
pub const IMP_ATTACK_COOLDOWN_MS: u32 = 700;
/// Telegrafía antes del primer golpe tras entrar en rango (ms).
pub const IMP_ACQUIRE_MS: u32 = 250;

/// Ojo / Torreta (amarillo): estático, dispara proyectiles lentos con línea de visión.
pub const EYE_HP: i32 = 20;
pub const EYE_RADIUS: f32 = 0.34;
pub const EYE_FIRE_INTERVAL_MS: u32 = 2200;
/// Reintento tras fallar la línea de visión.
pub const EYE_RETRY_MS: u32 = 250;
pub const EYE_INITIAL_DELAY_MIN_MS: u32 = 800;
pub const EYE_INITIAL_DELAY_SPAN_MS: u32 = 1200;
/// El sprite del Ojo muestra la pose de «carga» cuando su cooldown es menor.
pub const EYE_CHARGE_MS: u32 = 300;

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

// --- Escopeta de asalto (hitscan con perdigones) ---------------------------------

/// Cadencia entre disparos (bombeo incluido, 300 ms).
pub const SHOTGUN_COOLDOWN_MS: u32 = 300;
/// Alcance máximo de cada perdigón (celdas).
pub const SHOTGUN_RANGE: f32 = 14.0;
/// Daño por perdigón (5 perdigones ⇒ 30 como máximo).
pub const SHOTGUN_PELLET_DAMAGE: i32 = 6;
/// Desviación fija de los 5 perdigones: -4°, -2°, 0°, +2°, +4° (radianes).
pub const SHOTGUN_PELLET_ANGLES: [f32; 5] = [
    -0.069_813_17,
    -0.034_906_585,
    0.0,
    0.034_906_585,
    0.069_813_17,
];
/// Radio de impacto = radio de la entidad × este factor.
pub const SHOTGUN_HIT_RADIUS_SCALE: f32 = 1.15;

// --- Combo, score, orbes y rango -------------------------------------------------

/// Tiempo máximo sin bajas antes de resetear el combo.
pub const COMBO_TIMEOUT_MS: u32 = 3000;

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
/// Bonus al entrar en un sector nuevo.
pub const SCORE_SECTOR_CLEAR: u32 = 500;
/// Bonus fijo por completar la extracción.
pub const SCORE_EXTRACT: u32 = 1000;
/// Límite del bonus de tiempo: 90,0 s en décimas de segundo.
pub const TIME_BONUS_LIMIT_DS: u32 = 900;

/// Causa de fin de run (para la pantalla de derrota).
pub const DEATH_NONE: u8 = 0;
pub const DEATH_KILLED: u8 = 1;
pub const DEATH_BURNED: u8 = 2;

// --- Feedback del arma y partículas ---------------------------------------------

/// Duración del fogonazo en pantalla tras disparar.
pub const SHOT_FLASH_MS: u32 = 70;
/// Duración del retroceso del viewmodel.
pub const SHOT_RECOIL_MS: u32 = 120;
/// Duración del bombeo visual de la corredera (coincide con la cadencia).
pub const SHOT_PUMP_MS: u32 = SHOTGUN_COOLDOWN_MS;
/// Duración del hit marker en el centro.
pub const HIT_MARKER_MS: u32 = 100;
/// Duración del flash rojo de daño recibido.
pub const HURT_FLASH_MS: u32 = 130;

/// Chispas por perdigón que impacta, por muerte y por explosión.
pub const PARTICLE_COUNT_HIT: u32 = 3;
pub const PARTICLE_COUNT_DEATH: u32 = 10;
pub const PARTICLE_COUNT_EXPLOSION: u32 = 18;
pub const PARTICLE_SPEED_MIN: f32 = 1.5;
pub const PARTICLE_SPEED_MAX: f32 = 3.5;
pub const PARTICLE_TTL_MIN_MS: u32 = 140;
pub const PARTICLE_TTL_MAX_MS: u32 = 320;
/// Tamaño en celdas de una chispa (billboard 2×2).
pub const PARTICLE_WORLD_SIZE: f32 = 0.075;

/// Especies de partícula (color en el render).
pub const PK_SPARK: u8 = 0;
pub const PK_BLOOD: u8 = 1;
pub const PK_EMBER: u8 = 2;
pub const PK_PLASMA: u8 = 3;

// --- Eventos para la capa Android ------------------------------------------------

pub const EV_SHOT: u8 = 1;
pub const EV_HIT: u8 = 2;
pub const EV_EXPLOSION: u8 = 3;
pub const EV_HURT: u8 = 4;
pub const EV_PICKUP: u8 = 5;
pub const EV_SECTOR_CLEAR: u8 = 6;
pub const EV_GAME_OVER: u8 = 7;
pub const EV_EXTRACT: u8 = 8;
/// Pulso de proximidad del muro (lo dispara la capa Android con el ETA del HUD).
pub const EV_WALL_WARN: u8 = 9;
