//! Outrun Death — núcleo determinista y raycasting 2D.
//!
//! Este crate contiene toda la lógica del juego y el render por software.
//! La capa Android (Kotlin) solo presenta el framebuffer y maneja input/UI.

pub mod combat;
pub mod config;
pub mod entities;
pub mod ffi;
pub mod map;
pub mod raycast;
pub mod state;
pub mod waves;

/// Versión del crate, expuesta a la capa Android para diagnóstico.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
