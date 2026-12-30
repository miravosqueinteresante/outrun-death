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

use std::sync::Mutex;

use jni::objects::{JClass, JObject};
use jni::sys::{jboolean, jfloat, jint, jobject, jstring, JNI_FALSE};
use jni::JNIEnv;

use crate::entities::EntityKind;
use crate::raycast::FrameBuffer;
use crate::state::{GameState, InputFrame};

/// Sesión nativa: estado determinista + framebuffer preasignado.
pub struct Session {
    pub state: GameState,
    pub fb: FrameBuffer,
}

impl Session {
    pub fn new(seed: u32) -> Self {
        let mut state = GameState::new(seed);
        // Demo temporal (Task 10): una entidad de cada tipo frente al spawn para
        // verificar sprites en dispositivo. Task 11 lo reemplaza por el spawner
        // de oleadas.
        state.spawn_entity(EntityKind::Imp, 10.5, 7.2);
        state.spawn_entity(EntityKind::Eye, 11.5, 9.2);
        state.spawn_entity(EntityKind::Barrel, 9.5, 6.8);
        Self {
            state,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{VIEW_H, VIEW_W};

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
