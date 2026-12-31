//! Puente FFI/JNI mínimo entre Rust y la capa Android (Kotlin) — contrato v0.3.
//!
//! La superficie es deliberadamente pequeña: primitivos y buffers. Todas las
//! funciones se llaman desde el hilo de render de `GameSurfaceView`.
//!
//! Contrato con `object GameBridge` (Kotlin):
//! - `nativeVersion(): String`
//! - `nativeInit(seed: Int)`
//! - `nativeShutdown()`
//! - `nativeUpdate(moveX: Float, moveY: Float, turn: Float, fire: Boolean, dtMs: Int)`
//! - `nativeRender()`
//! - `nativeFrameBuffer(): ByteBuffer` (directo, 320*180*4 bytes RGBA)
//! - `nativeState(out: IntArray)` (21 ints, layout `STATE_LEN`)
//! - `nativeDrainEvents(out: IntArray): Int` (códigos `EV_*` del último frame)
//! - `nativeRadar(out: FloatArray): Int` (minimapa: jugador, salida y blips)

use std::sync::Mutex;

use jni::objects::{JClass, JFloatArray, JIntArray, JObject};
use jni::sys::{jboolean, jfloat, jint, jobject, jstring, JNI_FALSE};
use jni::JNIEnv;

use crate::config::{EXIT_X, EXIT_Y};
use crate::entities::EntityKind;
use crate::raycast::FrameBuffer;
use crate::state::{GameState, InputFrame};

/// Número de enteros del snapshot de HUD (`nativeState`).
pub const STATE_LEN: usize = 21;

/// Capacidad máxima de eventos drenados por frame (`nativeDrainEvents`).
pub const MAX_EVENTS_PER_FRAME: usize = 32;

/// Blips máximos del minimapa (`nativeRadar`).
pub const RADAR_MAX_BLIPS: usize = 32;
/// Flotantes del buffer de radar: [px, py, angle, count] + 3 por blip.
pub const RADAR_FLOATS: usize = 4 + RADAR_MAX_BLIPS * 3;

/// Códigos de tipo de blip del minimapa (coinciden con `RadarRenderer.kt`).
pub const BLIP_IMP: f32 = 0.0;
pub const BLIP_EYE: f32 = 1.0;
pub const BLIP_BARREL: f32 = 2.0;
pub const BLIP_ORB: f32 = 3.0;
pub const BLIP_EXIT: f32 = 4.0;

/// Sesión nativa: estado determinista + framebuffer preasignado.
pub struct Session {
    pub state: GameState,
    pub fb: FrameBuffer,
}

impl Session {
    pub fn new(seed: u32) -> Self {
        Self {
            state: GameState::new(seed),
            fb: FrameBuffer::new(),
        }
    }

    pub fn update(&mut self, input: InputFrame, dt_ms: u32) {
        self.state.update(input, dt_ms);
    }

    pub fn render(&mut self) {
        self.fb.render(&self.state);
    }

    #[inline]
    pub fn frame_ptr(&mut self) -> *mut u8 {
        self.fb.pixels.as_mut_ptr()
    }

    #[inline]
    pub fn frame_len(&self) -> usize {
        self.fb.pixels.len()
    }

    /// Snapshot de HUD en un array fijo (sin alocaciones en el camino caliente).
    /// Layout: [0] sector, [1] combo, [2] combo_timer_ms, [3] score, [4] hp,
    /// [5] fire_cooldown_ms, [6] game_over(0/1), [7] kills, [8] enemies_alive,
    /// [9] flash_ms, [10] recoil_ms, [11] hit_marker_ms, [12] hurt_flash_ms,
    /// [13] extracted(0/1), [14] wall_dist_x100, [15] exit_dist_x100,
    /// [16] elapsed_ds, [17] death_cause (0 ninguno, 1 KILLED, 2 BURNED),
    /// [18] wall_eta_ms, [19] wall_grace_ms, [20] pellets_hit (último disparo).
    pub fn hud_state(&self) -> [jint; STATE_LEN] {
        let s = &self.state;
        [
            s.sector as jint,
            s.combo as jint,
            s.combo_timer_ms as jint,
            s.score.min(jint::MAX as u32) as jint,
            s.player.hp,
            s.player.fire_cooldown_ms as jint,
            jint::from(s.game_over),
            s.kills as jint,
            s.enemies_alive() as jint,
            s.feedback.flash_ms as jint,
            s.feedback.recoil_ms as jint,
            s.feedback.hit_marker_ms as jint,
            s.feedback.hurt_flash_ms as jint,
            jint::from(s.extracted),
            (s.wall_distance() * 100.0).round() as jint,
            (s.exit_distance() * 100.0).round() as jint,
            s.elapsed_ds().min(jint::MAX as u32) as jint,
            jint::from(s.death_cause),
            s.wall_eta_ms().min(jint::MAX as u32) as jint,
            s.wall_grace_ms.min(jint::MAX as u32) as jint,
            jint::from(s.feedback.pellets_hit),
        ]
    }

    /// Copia los eventos del último frame a `out` y vacía la cola.
    pub fn drain_events(&mut self, out: &mut [jint]) -> usize {
        let n = self.state.events.len().min(out.len());
        for (slot, ev) in out.iter_mut().zip(self.state.events.drain(..n)) {
            *slot = jint::from(ev);
        }
        self.state.events.clear();
        n
    }

    /// Rellena el buffer del minimapa: [px, py, angle, count] + (x, y, kind) por blip.
    /// La salida va primero (siempre presente, kind 4), luego entidades vivas y orbes.
    pub fn fill_radar(&self, out: &mut [jfloat]) -> usize {
        if out.len() < 4 {
            return 0;
        }
        let s = &self.state;
        out[0] = s.player.x;
        out[1] = s.player.y;
        out[2] = s.player.angle;
        let capacity = (out.len() - 4) / 3;
        let mut n = 0usize;
        let mut push = |x: f32, y: f32, kind: f32| -> bool {
            if n >= capacity {
                return false;
            }
            let base = 4 + n * 3;
            out[base] = x;
            out[base + 1] = y;
            out[base + 2] = kind;
            n += 1;
            true
        };
        push(EXIT_X, EXIT_Y, BLIP_EXIT);
        for e in &s.entities {
            if !e.alive {
                continue;
            }
            let kind = match e.kind {
                EntityKind::Imp => BLIP_IMP,
                EntityKind::Eye => BLIP_EYE,
                EntityKind::Barrel => BLIP_BARREL,
            };
            if !push(e.x, e.y, kind) {
                break;
            }
        }
        for orb in &s.orbs {
            if !push(orb.x, orb.y, BLIP_ORB) {
                break;
            }
        }
        out[3] = n as jfloat;
        n
    }
}

/// Sesión activa. `Box` mantiene estable la dirección del framebuffer mientras
/// Kotlin use el `ByteBuffer` directo (válido entre `nativeInit` y `nativeShutdown`).
static SESSION: Mutex<Option<Box<Session>>> = Mutex::new(None);

/// Ejecuta `f` con la sesión activa si existe.
fn with_session<R>(f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    let mut guard = match SESSION.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.as_deref_mut().map(f)
}

/// `GameBridge.nativeVersion(): String` — smoke test del puente.
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeVersion<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jstring {
    match env.new_string(crate::VERSION) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Fuerza el uso del tipo `JClass` en la firma esperada por JNI para métodos estáticos.
#[allow(dead_code)]
fn _static_method_signature(_: JClass<'_>) {}

/// `GameBridge.nativeInit(seed: Int)` — crea (o reinicia) la sesión nativa.
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeInit<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    seed: jint,
) {
    let session = Box::new(Session::new(seed as u32));
    let mut guard = match SESSION.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard = Some(session);
}

/// `GameBridge.nativeShutdown()` — libera la sesión y el framebuffer.
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeShutdown<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
) {
    let mut guard = match SESSION.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard = None;
}

/// `GameBridge.nativeUpdate(moveX, moveY, turn, fire, dtMs)` — un paso de simulación.
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeUpdate<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    move_x: jfloat,
    move_y: jfloat,
    turn: jfloat,
    fire: jboolean,
    dt_ms: jint,
) {
    let input = InputFrame {
        move_x,
        move_y,
        turn,
        fire: fire != JNI_FALSE,
    };
    let dt = dt_ms.max(0) as u32;
    with_session(|s| s.update(input, dt));
}

/// `GameBridge.nativeRender()` — renderiza el estado actual al framebuffer RGBA.
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeRender<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
) {
    with_session(|s| s.render());
}

/// `GameBridge.nativeFrameBuffer(): ByteBuffer` — `ByteBuffer` directo sobre el
/// framebuffer de Rust (sin copia). Válido hasta el siguiente `nativeInit`/`nativeShutdown`.
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeFrameBuffer<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jobject {
    let mut guard = match SESSION.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let Some(session) = guard.as_deref_mut() else {
        return std::ptr::null_mut();
    };
    let ptr = session.frame_ptr();
    let len = session.frame_len();
    // SAFETY: `ptr` apunta al framebuffer de la sesión, con dirección estable
    // (Box) y `len` bytes válidos mientras la sesión exista.
    match unsafe { env.new_direct_byte_buffer(ptr, len) } {
        Ok(buf) => buf.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// `GameBridge.nativeState(out: IntArray)` — escribe el snapshot de HUD (21 ints).
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeState<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
    out: JIntArray<'local>,
) {
    let values = {
        let guard = match SESSION.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        match guard.as_deref() {
            Some(session) => session.hud_state(),
            None => [0; STATE_LEN],
        }
    };
    let _ = env.set_int_array_region(&out, 0, &values);
}

/// `GameBridge.nativeDrainEvents(out: IntArray): Int` — copia los códigos `EV_*`
/// generados en el último frame y vacía la cola. `out` con capacidad ≥ 32.
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeDrainEvents<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
    out: JIntArray<'local>,
) -> jint {
    let mut buf = [0; MAX_EVENTS_PER_FRAME];
    let count = {
        let mut guard = match SESSION.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        match guard.as_deref_mut() {
            Some(session) => session.drain_events(&mut buf),
            None => 0,
        }
    };
    if count > 0 {
        let _ = env.set_int_array_region(&out, 0, &buf[..count]);
    }
    count as jint
}

/// `GameBridge.nativeRadar(out: FloatArray): Int` — minimapa: escribe
/// [px, py, angle, count] + (x, y, kind) por blip y devuelve `count`.
/// `out` con capacidad ≥ `RADAR_FLOATS` (100).
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeRadar<'local>(
    env: JNIEnv<'local>,
    _this: JObject<'local>,
    out: JFloatArray<'local>,
) -> jint {
    let mut buf = [0f32; RADAR_FLOATS];
    let count = {
        let guard = match SESSION.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        match guard.as_deref() {
            Some(session) => session.fill_radar(&mut buf),
            None => 0,
        }
    };
    let _ = env.set_float_array_region(&out, 0, &buf[..4 + count * 3]);
    count as jint
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        EV_EXPLOSION, EV_HIT, EV_SHOT, EXIT_X, EXIT_Y, MAX_HP, SECTORS_PER_RUN, VIEW_H, VIEW_W,
    };
    use crate::sectors::Orb;
    use crate::state::InputFrame;

    #[test]
    fn version_is_not_empty() {
        assert!(!crate::VERSION.is_empty());
    }

    #[test]
    fn session_update_render_and_frame_buffer_work() {
        let mut session = Session::new(42);
        let ptr_before = session.frame_ptr();
        let len = session.frame_len();
        assert_eq!(len, (VIEW_W * VIEW_H * 4) as usize);
        session.update(
            InputFrame {
                move_y: 1.0,
                ..InputFrame::default()
            },
            16,
        );
        session.render();
        assert_eq!(session.state.tick, 1);
        assert_eq!(session.frame_ptr(), ptr_before);
        // El buffer está preasignado: renderizar no lo reubica.
        assert_eq!(&session.fb.pixels[0..4], &[13, 13, 18, 255]); // techo (gradiente)
    }

    #[test]
    fn hud_state_layout_matches_contract() {
        let session = Session::new(7);
        let hud = session.hud_state();
        assert_eq!(hud.len(), 21);
        assert_eq!(hud.len(), STATE_LEN);
        assert_eq!(hud[0], 1); // sector
        assert_eq!(hud[1], 0); // combo
        assert_eq!(hud[2], 0); // combo timer
        assert_eq!(hud[3], 0); // score
        assert_eq!(hud[4], MAX_HP);
        assert_eq!(hud[5], 0); // fire cooldown
        assert_eq!(hud[6], 0); // game over
        assert_eq!(hud[7], 0); // kills
        assert_eq!(hud[8], 3); // enemigos vivos en S1 (2 Imp + 1 Barril)
        assert_eq!(&hud[9..13], &[0, 0, 0, 0]); // flash/recoil/hit/hurt
        assert_eq!(hud[13], 0); // extracted
        assert_eq!(hud[14], 210); // wall_dist = (2.5 - 0.4) * 100
        assert_eq!(hud[15], 1200); // exit_dist = (14.5 - 2.5) * 100
        assert_eq!(hud[16], 0); // elapsed_ds
        assert_eq!(hud[17], 0); // death cause
        assert_eq!(hud[18], 6045); // ETA: 2500 ms gracia + 1.95 / 0.55 s
        assert_eq!(hud[19], 2500); // wall_grace_ms
        assert_eq!(hud[20], 0); // pellets_hit
    }

    #[test]
    fn hud_state_reflects_fire_and_run_end() {
        let mut session = Session::new(7);
        session.update(
            InputFrame {
                fire: true,
                ..InputFrame::default()
            },
            16,
        );
        let hud = session.hud_state();
        assert!(hud[5] > 0, "fire cooldown tras disparar");
        assert!(hud[9] > 0, "flash_ms");
        assert!(hud[10] > 0, "recoil_ms");
        assert!(hud[20] > 0, "pellets_hit con el barril/Imp del spawn");

        // Quemado por el muro: death_cause = 2 y game_over.
        session.state.wall_x = session.state.player.x - 0.1;
        session.update(InputFrame::default(), 100);
        let hud = session.hud_state();
        assert_eq!(hud[6], 1);
        assert_eq!(hud[4], 0);
        assert_eq!(hud[17], 2);
        assert!(hud[14] <= 20, "wall_dist casi 0 al quemarse: {}", hud[14]);
    }

    #[test]
    fn hud_state_reports_extraction() {
        let mut session = Session::new(5);
        session.state.load_sector(SECTORS_PER_RUN);
        session.state.player.x = EXIT_X;
        session.state.player.y = EXIT_Y;
        session.update(InputFrame::default(), 16);
        let hud = session.hud_state();
        assert_eq!(hud[13], 1, "extracted");
        assert_eq!(hud[6], 0, "no game over");
        assert_eq!(hud[0], SECTORS_PER_RUN as i32);
        // Bonus: 1000 extracción + (900 - 0) * 3 / 2 = 1350.
        assert!(hud[3] >= 2350, "score con bonus: {}", hud[3]);
    }

    #[test]
    fn events_are_exposed_and_drained() {
        let mut session = Session::new(7);
        session.state.entities.clear(); // disparo sin objetivos: solo EV_SHOT
        session.update(
            InputFrame {
                fire: true,
                ..InputFrame::default()
            },
            16,
        );
        let mut out = [0; MAX_EVENTS_PER_FRAME];
        let n = session.drain_events(&mut out);
        assert_eq!(n, 1);
        assert_eq!(out[0], i32::from(EV_SHOT));
        assert_eq!(session.drain_events(&mut out), 0);

        // Disparar a un barril y a un imp: SHOT + HIT + EXPLOSION.
        let mut session = Session::new(7);
        session.state.entities.clear();
        session.state.spawn_entity(EntityKind::Barrel, 4.5, 8.5);
        session.update(
            InputFrame {
                fire: true,
                ..InputFrame::default()
            },
            16,
        );
        let n = session.drain_events(&mut out);
        let events = &out[..n];
        assert!(events.contains(&i32::from(EV_SHOT)));
        assert!(events.contains(&i32::from(EV_HIT)));
        assert!(events.contains(&i32::from(EV_EXPLOSION)));
    }

    #[test]
    fn radar_lists_exit_first_then_entities_and_orbs() {
        let mut session = Session::new(7);
        session.state.orbs.push(Orb { x: 3.5, y: 8.5, heal: 8 });
        let mut buf = [0f32; RADAR_FLOATS];
        let count = session.fill_radar(&mut buf);
        assert_eq!(count, 5); // salida + 2 Imp + 1 Barril + 1 orbe
        assert_eq!(buf[0], 2.5); // player x
        assert_eq!(buf[1], 8.5); // player y
        assert_eq!(buf[2], 0.0); // angle
        assert_eq!(buf[3], 5.0);
        // La salida es el primer blip (kind 4).
        assert_eq!(&buf[4..7], &[EXIT_X, EXIT_Y, BLIP_EXIT]);
        // Plantilla S1 en orden de filas: Imp (12.5,6.5), Barril (11.5,8.5), Imp (12.5,8.5).
        assert_eq!(&buf[7..10], &[12.5, 6.5, BLIP_IMP]);
        assert_eq!(&buf[10..13], &[11.5, 8.5, BLIP_BARREL]);
        assert_eq!(&buf[13..16], &[12.5, 8.5, BLIP_IMP]);
        assert_eq!(&buf[16..19], &[3.5, 8.5, BLIP_ORB]);
    }

    #[test]
    fn radar_caps_blips_and_skips_dead_entities() {
        let mut session = Session::new(7);
        session.state.entities.clear();
        let dead = session.state.spawn_entity(EntityKind::Imp, 9.5, 7.5);
        session.state.entities[dead].alive = false;
        for i in 0..(RADAR_MAX_BLIPS + 10) {
            session.state.orbs.push(Orb {
                x: 4.0 + (i % 8) as f32 * 0.1,
                y: 4.0,
                heal: 8,
            });
        }
        let mut buf = [0f32; RADAR_FLOATS];
        let count = session.fill_radar(&mut buf);
        assert_eq!(count, RADAR_MAX_BLIPS); // salida + 31 orbes
        assert_eq!(buf[3], RADAR_MAX_BLIPS as f32);
        assert_eq!(buf[6], BLIP_EXIT);
    }

    #[test]
    fn frame_buffer_roundtrip_through_global_session() {
        {
            let mut guard = SESSION.lock().unwrap();
            *guard = Some(Box::new(Session::new(7)));
        }
        with_session(|s| s.render());
        let ptr = with_session(|s| s.frame_ptr()).unwrap();
        assert!(!ptr.is_null());
        let len = with_session(|s| s.frame_len()).unwrap();
        assert_eq!(len, (VIEW_W * VIEW_H * 4) as usize);
        let sample = unsafe { std::slice::from_raw_parts(ptr, 4) };
        assert_eq!(sample, &[13, 13, 18, 255]);
        let mut guard = SESSION.lock().unwrap();
        assert!(guard.take().is_some());
    }
}
