package com.outrundeath.game

import android.content.Context
import java.util.concurrent.LinkedBlockingQueue

/** Códigos de evento del núcleo Rust (`EV_*` en `core/src/config.rs`). */
object GameEvents {
    const val SHOT = 1
    const val HIT = 2
    const val EXPLOSION = 3
    const val HURT = 4
    const val DASH = 5
    const val PICKUP = 6
    const val GAME_OVER = 7
    const val WAVE = 8
}

/**
 * Hilo dedicado para audio y hápticos.
 *
 * El hilo de render solo encola el evento (`offer` no bloqueante, sin alocar:
 * los códigos 1..8 usan el caché de Integer). Así `AudioTrack.play()` /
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
        when (event) {
            GameEvents.SHOT -> {
                audio.play(SfxGen.SHOT)
                haptics.pulse(10L)
            }
            GameEvents.HIT -> audio.play(SfxGen.HIT)
            GameEvents.EXPLOSION -> {
                audio.play(SfxGen.EXPLOSION)
                haptics.pulse(24L)
            }
            GameEvents.HURT -> {
                audio.play(SfxGen.HURT)
                haptics.pulse(30L)
            }
            GameEvents.DASH -> {
                audio.play(SfxGen.DASH)
                haptics.pulse(12L)
            }
            GameEvents.PICKUP -> audio.play(SfxGen.PICKUP)
            GameEvents.WAVE -> audio.play(SfxGen.WAVE)
            GameEvents.GAME_OVER -> {
                audio.play(SfxGen.GAME_OVER)
                haptics.pulse(60L)
            }
        }
    }
}
