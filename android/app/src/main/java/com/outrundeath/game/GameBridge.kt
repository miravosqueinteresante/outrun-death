package com.outrundeath.game

/**
 * Puente JNI hacia el núcleo Rust (`liboutrun_core.so`).
 *
 * Mantener la superficie mínima: primitivos, buffers y estado simple.
 */
object GameBridge {
    init {
        System.loadLibrary("outrun_core")
    }

    /** Versión del crate Rust, usada como smoke test del puente. */
    external fun nativeVersion(): String
}
