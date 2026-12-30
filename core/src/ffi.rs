//! Puente FFI/JNI mínimo entre Rust y la capa Android (Kotlin).
//!
//! La superficie se mantiene deliberadamente pequeña: primitivos y buffers.

use jni::objects::{JClass, JObject};
use jni::sys::jstring;
use jni::JNIEnv;

/// `GameBridge.nativeVersion(): String` (Kotlin, método de instancia en `object`).
///
/// Firma JNI: `(JNIEnv*, jobject) -> jstring`.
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

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_not_empty() {
        assert!(!crate::VERSION.is_empty());
    }
}
