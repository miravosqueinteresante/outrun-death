//! Puente FFI/JNI mínimo entre Rust y la capa Android (Kotlin).
//!
//! La superficie se mantiene deliberadamente pequeña: primitivos y buffers.
//! Todas las funciones se llaman desde el hilo de render de `GameSurfaceView`,
//! por lo que la sesión se accede de forma serializada.
//!
//! Contrato con `object GameBridge` (Kotlin):
//! - `nativeVersion(): String`
//! - `nativeInit(seed: Int)`
//! - `nativeShutdown()`
//! - `nativeUpdate(moveX: Float, moveY: Float, turn: Float, dash: Boolean, dtMs: Int)`
//! - `nativeRender()`
//! - `nativeFrameBuffer(): ByteBuffer` (directo, 320*180*4 bytes RGBA)
//! - `nativeDashCooldownMs(): Int` (ms restantes de cooldown; 0 = dash listo)
//! - `nativeState(out: IntArray)` (snapshot de HUD, layout `STATE_LEN`)
//! - `nativeDrainEvents(out: IntArray): Int` (códigos `EV_*` del último frame)
//! - `nativeRadar(out: FloatArray): Int` (minimapa: jugador + blips)

use std::sync::Mutex;

use jni::objects::{JClass, JFloatArray, JIntArray, JObject};
use jni::sys::{jboolean, jfloat, jint, jobject, jstring, JNI_FALSE};
use jni::JNIEnv;

use crate::entities::EntityKind;
use crate::raycast::FrameBuffer;
use crate::state::{GameState, InputFrame};

/// Número de enteros del snapshot de HUD (`nativeState`).
pub const STATE_LEN: usize = 13;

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

    /// Snapshot de HUD en un array fijo (sin alocaciones en el camino caliente).
    /// Layout: [wave, combo, combo_timer_ms, score, hp, dash_cooldown_ms,
    /// game_over(0/1), kills, enemies_alive, flash_ms, recoil_ms, hit_marker_ms,
    /// hurt_flash_ms].
    pub fn hud_state(&self) -> [jint; STATE_LEN] {
        let s = &self.state;
        [
            s.wave as jint,
            s.combo as jint,
            s.combo_timer_ms as jint,
            s.score.min(jint::MAX as u32) as jint,
            s.player.hp,
            s.player.dash_cooldown_ms as jint,
            jint::from(s.game_over),
            s.kills as jint,
            s.enemies_alive() as jint,
            s.feedback.flash_ms as jint,
            s.feedback.recoil_ms as jint,
            s.feedback.hit_marker_ms as jint,
            s.feedback.hurt_flash_ms as jint,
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
    /// Primero entidades vivas (Imp/Ojo/Barril) y luego orbes; devuelve el nº de blips.
    pub fn fill_radar(&self, out: &mut [jfloat]) -> usize {
        if out.len() < 4 {
            return 0;
        }
        let s = &self.state;
        out[0] = s.player.x;
        out[1] = s.player.y;
        out[2] = s.player.angle;
        let mut n = 0usize;
        let capacity = (out.len() - 4) / 3;
        for e in &s.entities {
            if !e.alive || n >= capacity {
                break;
            }
            let base = 4 + n * 3;
            out[base] = e.x;
            out[base + 1] = e.y;
            out[base + 2] = match e.kind {
                EntityKind::Imp => BLIP_IMP,
                EntityKind::Eye => BLIP_EYE,
                EntityKind::Barrel => BLIP_BARREL,
            };
            n += 1;
        }
        for orb in &s.orbs {
            if n >= capacity {
                break;
            }
            let base = 4 + n * 3;
            out[base] = orb.x;
            out[base + 1] = orb.y;
            out[base + 2] = BLIP_ORB;
            n += 1;
        }
        out[3] = n as jfloat;
        n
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
/// No aloca en cada frame: el framebuffer se reserva una sola vez.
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

/// `GameBridge.nativeUpdate(moveX, moveY, turn, dash, dtMs)` — un paso de simulación.
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeUpdate<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    move_x: jfloat,
    move_y: jfloat,
    turn: jfloat,
    dash: jboolean,
    dt_ms: jint,
) {
    let input = InputFrame {
        move_x,
        move_y,
        turn,
        dash: dash != JNI_FALSE,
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

/// `GameBridge.nativeDashCooldownMs(): Int` — milisegundos restantes de cooldown
/// del dash (0 = listo). La UI lo usa para dibujar el botón DASH.
#[no_mangle]
pub extern "system" fn Java_com_outrundeath_game_GameBridge_nativeDashCooldownMs<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> jint {
    with_session(|s| s.state.player.dash_cooldown_ms as jint).unwrap_or(0)
}

/// `GameBridge.nativeState(out: IntArray)` — escribe el snapshot de HUD.
/// Layout: [0]=wave, [1]=combo, [2]=combo_timer_ms, [3]=score, [4]=hp,
/// [5]=dash_cooldown_ms, [6]=game_over (0/1), [7]=kills, [8]=enemies_alive.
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
/// generados en el último frame y vacía la cola. Devuelve cuántos se copiaron.
/// `out` debe tener capacidad ≥ `MAX_EVENTS_PER_FRAME` (32).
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
/// `out` debe tener capacidad ≥ `RADAR_FLOATS` (100).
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
    use crate::config::{VIEW_H, VIEW_W};
    use crate::waves::Orb;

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
        // El buffer está preasignado: actualizar y renderizar no lo reubica.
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
        let first_pixel = &session.fb.pixels[0..4];
        assert_eq!(first_pixel, &[0, 0, 0, 255]);
    }

    #[test]
    fn hud_state_reflects_session() {
        let mut session = Session::new(7);
        let hud = session.hud_state();
        assert_eq!(hud[0], 1); // wave
        assert_eq!(hud[1], 0); // combo
        assert_eq!(hud[2], 0); // combo timer
        assert_eq!(hud[3], 0); // score
        assert_eq!(hud[4], 100); // hp
        assert_eq!(hud[5], 0); // dash cooldown
        assert_eq!(hud[6], 0); // game over
        assert_eq!(hud[7], 0); // kills
        assert_eq!(hud[8], 0); // enemies alive
        assert_eq!(hud.len(), STATE_LEN);
        assert_eq!(&hud[9..13], &[0, 0, 0, 0]); // flash, recoil, hit marker, hurt flash

        // Dash activa cooldown y el HUD lo refleja.
        session.update(
            InputFrame {
                dash: true,
                ..InputFrame::default()
            },
            16,
        );
        assert!(session.hud_state()[5] > 0);

        // Muerte → game_over en el snapshot.
        session.state.player.hp = 0;
        session.update(InputFrame::default(), 16);
        assert_eq!(session.hud_state()[6], 1);
        assert_eq!(session.hud_state()[4], 0);
    }

    #[test]
    fn events_are_exposed_and_drained() {
        use crate::config::{EV_DASH, EV_HIT, EV_SHOT};
        use crate::entities::EntityKind;

        let mut session = Session::new(7);
        session.update(
            InputFrame {
                dash: true,
                ..InputFrame::default()
            },
            16,
        );
        let mut out = [0; MAX_EVENTS_PER_FRAME];
        let n = session.drain_events(&mut out);
        assert_eq!(n, 1);
        assert_eq!(out[0], jint::from(EV_DASH));
        // La cola quedó vacía tras drenar.
        assert_eq!(session.drain_events(&mut out), 0);

        // Auto-fire con un Imp en la mira → eventos SHOT + HIT y timers de feedback.
        session.state.pending_imps = 0;
        session.state.pending_eyes = 0;
        session.state.pending_barrels = 0;
        session.state.spawn_entity(EntityKind::Imp, 10.5, 7.5);
        session.update(InputFrame::default(), 16);
        let n = session.drain_events(&mut out);
        assert_eq!(&out[..n], &[jint::from(EV_SHOT), jint::from(EV_HIT)]);
        let hud = session.hud_state();
        assert!(hud[9] > 0, "flash_ms");
        assert!(hud[10] > 0, "recoil_ms");
        assert!(hud[11] > 0, "hit_marker_ms");
        assert_eq!(hud[12], 0, "hurt_flash_ms");
    }

    #[test]
    fn radar_reports_player_and_blips_in_stable_order() {
        let mut session = Session::new(7);
        session.state.pending_imps = 0;
        session.state.pending_eyes = 0;
        session.state.pending_barrels = 0;
        session.state.spawn_entity(EntityKind::Imp, 10.5, 7.5);
        session.state.spawn_entity(EntityKind::Eye, 11.5, 9.5);
        session.state.spawn_entity(EntityKind::Barrel, 9.5, 6.5);
        session.state.orbs.push(Orb { x: 8.5, y: 8.5, heal: 8 });

        let mut buf = [0f32; RADAR_FLOATS];
        let count = session.fill_radar(&mut buf);
        assert_eq!(count, 4);
        assert_eq!(buf[0], 7.5); // player x
        assert_eq!(buf[1], 7.5); // player y
        assert_eq!(buf[2], 0.0); // angle
        assert_eq!(buf[3], 4.0); // count
        assert_eq!(&buf[4..7], &[10.5, 7.5, BLIP_IMP]);
        assert_eq!(&buf[7..10], &[11.5, 9.5, BLIP_EYE]);
        assert_eq!(&buf[10..13], &[9.5, 6.5, BLIP_BARREL]);
        assert_eq!(&buf[13..16], &[8.5, 8.5, BLIP_ORB]);
    }

    #[test]
    fn radar_caps_blips_and_skips_dead_entities() {
        let mut session = Session::new(7);
        session.state.pending_imps = 0;
        session.state.pending_eyes = 0;
        session.state.pending_barrels = 0;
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
        assert_eq!(count, RADAR_MAX_BLIPS);
        assert_eq!(buf[3], RADAR_MAX_BLIPS as f32);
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
        // Lectura de muestra desde el puntero entregado a Kotlin.
        let sample = unsafe { std::slice::from_raw_parts(ptr, 4) };
        assert_eq!(sample, &[0, 0, 0, 255]);
        let mut guard = SESSION.lock().unwrap();
        assert!(guard.take().is_some());
    }
}
