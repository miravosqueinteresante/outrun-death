package com.outrundeath.game

import java.nio.ByteBuffer

/**
 * Layout del snapshot de estado que escribe `GameBridge.nativeState(out)`.
 * Debe coincidir con `Session::hud_state` en `core/src/ffi.rs`.
 */
object StateIndex {
    const val LEN = 13
    const val WAVE = 0
    const val COMBO = 1
    const val COMBO_TIMER_MS = 2
    const val SCORE = 3
    const val HP = 4
    const val DASH_COOLDOWN_MS = 5
    const val GAME_OVER = 6
    const val KILLS = 7
    const val ENEMIES_ALIVE = 8
    const val FLASH_MS = 9
    const val RECOIL_MS = 10
    const val HIT_MARKER_MS = 11
    const val HURT_FLASH_MS = 12
}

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

    /** Escribe el snapshot de HUD en `out` según [StateIndex]. Sin alocaciones. */
    external fun nativeState(out: IntArray)

    /**
     * Copia los códigos de evento `EV_*` del último frame a `out` (capacidad ≥ 32)
     * y vacía la cola. Devuelve cuántos eventos escribió. Base de audio/hápticos (Task 14).
     */
    external fun nativeDrainEvents(out: IntArray): Int

    /**
     * Minimapa: escribe [px, py, angle, count] + (x, y, kind) por blip en `radar`
     * (capacidad ≥ 100) y devuelve `count`. Kind: 0=Imp, 1=Ojo, 2=Barril, 3=Orbe.
     */
    external fun nativeRadar(out: FloatArray): Int
}
