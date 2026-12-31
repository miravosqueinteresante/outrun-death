package com.outrundeath.game

import java.nio.ByteBuffer

/**
 * Layout del snapshot de estado que escribe `GameBridge.nativeState(out)`.
 * Debe coincidir con `Session::hud_state` en `core/src/ffi.rs` (contrato v0.3, 21 ints).
 */
object StateIndex {
    const val LEN = 21
    const val SECTOR = 0
    const val COMBO = 1
    const val COMBO_TIMER_MS = 2
    const val SCORE = 3
    const val HP = 4
    const val FIRE_COOLDOWN_MS = 5
    const val GAME_OVER = 6
    const val KILLS = 7
    const val ENEMIES_ALIVE = 8
    const val FLASH_MS = 9
    const val RECOIL_MS = 10
    const val HIT_MARKER_MS = 11
    const val HURT_FLASH_MS = 12
    const val EXTRACTED = 13
    const val WALL_DIST_X100 = 14
    const val EXIT_DIST_X100 = 15
    const val ELAPSED_DS = 16
    const val DEATH_CAUSE = 17
    const val WALL_ETA_MS = 18
    const val WALL_GRACE_MS = 19
    const val PELLETS_HIT = 20
}

/** Causa de fin de run en `state[StateIndex.DEATH_CAUSE]`. */
object DeathCause {
    const val NONE = 0
    const val KILLED = 1
    const val BURNED = 2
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

    /** Avanza la simulación un paso: movimiento normalizado, giro y disparo manual. */
    external fun nativeUpdate(
        moveX: Float,
        moveY: Float,
        turn: Float,
        fire: Boolean,
        dtMs: Int,
    )

    /** Renderiza el estado actual al framebuffer RGBA 320×180 de Rust. */
    external fun nativeRender()

    /**
     * `ByteBuffer` directo (sin copia) sobre el framebuffer de Rust.
     * Válido solo entre [nativeInit] y [nativeShutdown].
     */
    external fun nativeFrameBuffer(): ByteBuffer?

    /** Escribe el snapshot de HUD en `out` según [StateIndex]. Sin alocaciones. */
    external fun nativeState(out: IntArray)

    /**
     * Copia los códigos de evento `EV_*` del último frame a `out` (capacidad ≥ 32)
     * y vacía la cola. Devuelve cuántos eventos escribió. Base de audio/hápticos.
     */
    external fun nativeDrainEvents(out: IntArray): Int

    /**
     * Minimapa: escribe [px, py, angle, count] + (x, y, kind) por blip en `radar`
     * (capacidad ≥ 100) y devuelve `count`. Kind: 0=Imp, 1=Ojo, 2=Barril, 3=Orbe, 4=Salida.
     */
    external fun nativeRadar(out: FloatArray): Int
}
