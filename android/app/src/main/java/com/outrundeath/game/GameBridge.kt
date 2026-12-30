package com.outrundeath.game

import java.nio.ByteBuffer

/**
 * Puente JNI hacia el núcleo Rust (`liboutrun_core.so`).
 *
 * Mantener la superficie mínima: primitivos, buffers y estado simple.
 * Todas las llamadas nativas se hacen desde el hilo de render de [GameSurfaceView].
 */
object GameBridge {
    init {
        System.loadLibrary("outrun_core")
    }

    /** Versión del crate Rust, usada como smoke test del puente. */
    external fun nativeVersion(): String

    /** Crea (o reinicia) la sesión nativa; el framebuffer se reserva una sola vez. */
    external fun nativeInit(seed: Int)

    /** Libera la sesión nativa; invalida cualquier `ByteBuffer` obtenido antes. */
    external fun nativeShutdown()

    /** Avanza la simulación un paso: movimiento normalizado, giro y dash. */
    external fun nativeUpdate(
        moveX: Float,
        moveY: Float,
        turn: Float,
        dash: Boolean,
        dtMs: Int,
    )

    /** Renderiza el estado actual al framebuffer RGBA 320×180 de Rust. */
    external fun nativeRender()

    /**
     * `ByteBuffer` directo (sin copia) sobre el framebuffer de Rust.
     * Válido solo entre [nativeInit] y [nativeShutdown].
     */
    external fun nativeFrameBuffer(): ByteBuffer?

    /** Milisegundos restantes de cooldown del dash (0 = listo). */
    external fun nativeDashCooldownMs(): Int
}
