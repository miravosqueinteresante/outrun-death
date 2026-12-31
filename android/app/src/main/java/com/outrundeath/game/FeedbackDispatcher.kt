package com.outrundeath.game

import android.content.Context
import java.util.concurrent.LinkedBlockingQueue

/** Códigos de evento del núcleo Rust (`EV_*` en `core/src/config.rs`, contrato v0.3). */
object GameEvents {
    const val SHOT = 1
    const val HIT = 2
    const val EXPLOSION = 3
    const val HURT = 4
    const val PICKUP = 5
    const val SECTOR_CLEAR = 6
    const val GAME_OVER = 7
    const val EXTRACT = 8
    const val WALL_WARN = 9
    const val COUNT = 9

    /** Pista de [SfxGen] para un evento (-1 si el evento no tiene sonido). */
    fun soundFor(event: Int): Int = when (event) {
        SHOT -> SfxGen.SHOT
        HIT -> SfxGen.HIT
        EXPLOSION -> SfxGen.EXPLOSION
        HURT -> SfxGen.HURT
        PICKUP -> SfxGen.PICKUP
        SECTOR_CLEAR -> SfxGen.SECTOR_CLEAR
        GAME_OVER -> SfxGen.GAME_OVER
        EXTRACT -> SfxGen.EXTRACT
        WALL_WARN -> SfxGen.WALL_WARN
        else -> -1
    }

    /** Duración del pulso háptico en ms (0 = sin vibración). */
    fun hapticMs(event: Int): Long = when (event) {
        SHOT -> 10L
        EXPLOSION -> 24L
        HURT -> 30L
        GAME_OVER -> 60L
        EXTRACT -> 40L
        WALL_WARN -> 18L
        else -> 0L
    }
}

/**
 * Hilo dedicado para audio y hápticos.
 *
 * El hilo de render solo encola el evento (`offer` no bloqueante, sin alocar:
 * los códigos 1..9 usan el caché de Integer). Así `AudioTrack.play()` /
 * `reloadStaticData()` o `Vibrator.vibrate()` (que pueden tardar decenas de ms
 * en el primer uso) nunca añaden stutter al frame.
 */
class FeedbackDispatcher(context: Context) {
    private val appContext = context.applicationContext
    private val queue = LinkedBlockingQueue<Int>()

    @Volatile
    private var running = false
    private var thread: Thread? = null

    /** Arranca el hilo trabajador (abre el audio dentro de él). Idempotente. */
    fun start() {
        if (running) return
        running = true
        thread = Thread({ loop() }, "OutrunFeedback").also { it.start() }
    }

    /** Encola un evento [GameEvents] desde el hilo de render. Nunca bloquea. */
    fun post(event: Int) {
        queue.offer(event)
    }

    /** Detiene el hilo, descarta pendientes y libera el audio. */
    fun stop() {
        running = false
        val t = thread
        thread = null
        if (t != null) {
            t.interrupt()
            try {
                t.join(600)
            } catch (_: InterruptedException) {
                Thread.currentThread().interrupt()
            }
        }
        queue.clear()
    }

    private fun loop() {
        val audio = AudioSynth()
        val haptics = Haptics(appContext)
        audio.open()
        try {
            while (running) {
                val event = try {
                    queue.take()
                } catch (_: InterruptedException) {
                    break
                }
                dispatch(event, audio, haptics)
            }
        } finally {
            audio.release()
        }
    }

    private fun dispatch(event: Int, audio: AudioSynth, haptics: Haptics) {
        val sound = GameEvents.soundFor(event)
        if (sound >= 0) audio.play(sound)
        val haptic = GameEvents.hapticMs(event)
        if (haptic > 0L) haptics.pulse(haptic)
    }
}
