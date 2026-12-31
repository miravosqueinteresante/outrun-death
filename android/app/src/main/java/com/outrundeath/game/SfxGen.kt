package com.outrundeath.game

import kotlin.math.PI
import kotlin.math.exp
import kotlin.math.min
import kotlin.math.sin

/**
 * Síntesis procedural de efectos de sonido (PCM 16-bit mono, 22050 Hz).
 *
 * Sin archivos de audio: todo se genera en memoria al abrir el audio.
 * Funciones puras y deterministas (ruido con LCG de semilla fija) → testeables en JVM.
 */
object SfxGen {
    const val SAMPLE_RATE = 22050

    /** Índices de sonido (coinciden con las pistas de [AudioSynth]). */
    const val SHOT = 0
    const val HIT = 1
    const val EXPLOSION = 2
    const val HURT = 3
    const val PICKUP = 4
    const val SECTOR_CLEAR = 5
    const val GAME_OVER = 6
    const val EXTRACT = 7
    const val WALL_WARN = 8
    const val COUNT = 9

    private const val TAU = 2.0 * PI

    /** Genera todos los SFX en orden de índice. */
    fun all(): Array<ShortArray> = arrayOf(
        shot(),
        hit(),
        explosion(),
        hurt(),
        pickup(),
        sectorClear(),
        gameOver(),
        extract(),
        wallWarn(),
    )

    /** Escopetazo (~90 ms): ráfaga de ruido + golpe grave que decae rápido. */
    fun shot(): ShortArray = synth(90, 0x51, 0.90) { t, nz, low ->
        val decay = exp(-t / 0.025)
        val thumpFreq = 105.0 - 55.0 * (t / 0.090)
        val thump = sin(TAU * thumpFreq * t) * exp(-t / 0.038)
        nz * 0.50 * decay + low * 0.35 * decay + thump * 0.75
    }

    /** Impacto / hitmarker (~55 ms): tic agudo descendente. */
    fun hit(): ShortArray = synth(55, 0x77, 0.55) { t, nz, _ ->
        val decay = exp(-t / 0.012)
        val freq = 1500.0 - 6000.0 * t
        val tone = sin(TAU * freq * t)
        tone * 0.60 * decay + nz * 0.35 * exp(-t / 0.006)
    }

    /** Explosión (~380 ms): ruido grave filtrado + sub-grave descendente. */
    fun explosion(): ShortArray = synth(380, 0xA3, 0.95) { t, nz, low ->
        val decay = exp(-t / 0.110)
        val subFreq = 72.0 - 42.0 * (t / 0.380)
        val sub = sin(TAU * subFreq * t) * exp(-t / 0.130)
        low * 0.85 * decay + nz * 0.22 * exp(-t / 0.020) + sub * 0.60
    }

    /** Daño recibido (~170 ms): zumbido en diente de sierra descendente. */
    fun hurt(): ShortArray = synth(170, 0xC5, 0.60) { t, nz, _ ->
        val freq = 260.0 - 140.0 * (t / 0.170)
        val phase = (freq * t) % 1.0
        val saw = 2.0 * phase - 1.0
        saw * exp(-t / 0.070) * 0.70 + nz * 0.25 * exp(-t / 0.020)
    }

    /** Orbe recogido (~140 ms): blip ascendente brillante. */
    fun pickup(): ShortArray = synth(140, 0x1B, 0.50) { t, _, _ ->
        val freq = 660.0 + 520.0 * (t / 0.140)
        sin(TAU * freq * t) * exp(-t / 0.060)
    }

    /** Sector superado (~300 ms): dos notas ascendentes (C5 → G5). */
    fun sectorClear(): ShortArray = synth(300, 0x2D, 0.45) { t, _, _ ->
        if (t < 0.11) {
            sin(TAU * 523.25 * t) * exp(-t / 0.100)
        } else {
            val tt = t - 0.13
            if (tt < 0.0) 0.0 else sin(TAU * 783.99 * tt) * exp(-tt / 0.100) * min(1.0, tt / 0.004)
        }
    }

    /** Game over (~520 ms): diente de sierra descendente grave. */
    fun gameOver(): ShortArray = synth(520, 0x3F, 0.55) { t, _, _ ->
        val freq = 330.0 * (1.0 - 0.78 * (t / 0.520))
        val phase = (freq * t) % 1.0
        val saw = 2.0 * phase - 1.0
        val env = exp(-t / 0.220)
        saw * 0.65 * env + sin(TAU * freq * t) * 0.30 * env
    }

    /** Extracción (~560 ms): fanfarria ascendente de cuatro notas (C5-E5-G5-C6). */
    fun extract(): ShortArray = synth(560, 0x5B, 0.50) { t, _, _ ->
        val note: Double
        val start: Double
        when {
            t < 0.13 -> {
                note = 523.25
                start = 0.0
            }
            t < 0.26 -> {
                note = 659.25
                start = 0.13
            }
            t < 0.39 -> {
                note = 783.99
                start = 0.26
            }
            else -> {
                note = 1046.50
                start = 0.39
            }
        }
        val tt = t - start
        val env = min(1.0, tt / 0.006) * exp(-tt / 0.16)
        sin(TAU * note * tt) * env
    }

    /** Aviso de proximidad del muro (~180 ms): doble pulso grave ascendente. */
    fun wallWarn(): ShortArray = synth(180, 0xD7, 0.80) { t, nz, low ->
        val tone = when {
            t < 0.080 -> sin(TAU * 185.0 * t) * exp(-t / 0.035)
            t < 0.100 -> 0.0
            else -> {
                val tt = t - 0.100
                sin(TAU * 247.0 * tt) * exp(-tt / 0.035)
            }
        }
        tone * 0.78 + low * 0.22 * exp(-t / 0.045) + nz * 0.06 * exp(-t / 0.018)
    }

    /**
     * Motor común: `gen(t, nz, low)` devuelve la muestra en [-1,1] para t en segundos,
     * `nz` ruido blanco y `low` ruido filtrado paso-bajo. Aplica ataque (1,5 ms),
     * fade-out (4 ms) y cuantiza a 16 bits con clamp.
     */
    private inline fun synth(
        durationMs: Int,
        seed: Int,
        gain: Double,
        gen: (t: Double, nz: Double, low: Double) -> Double,
    ): ShortArray {
        val n = SAMPLE_RATE * durationMs / 1000
        val raw = DoubleArray(n)
        var rng = seed or 1
        var lowpass = 0.0
        val attackSamples = 0.0015 * SAMPLE_RATE
        val releaseSamples = 0.004 * SAMPLE_RATE
        var peak = 0.0
        for (i in 0 until n) {
            val t = i.toDouble() / SAMPLE_RATE
            rng = rng * 1664525 + 1013904223
            val nz = ((rng ushr 8) and 0xFFFF) / 32768.0 - 1.0
            lowpass += (nz - lowpass) * 0.10
            var v = gen(t, nz, lowpass) * gain
            // Ataque y fade-out lineales: evita clics al inicio/fin.
            if (i < attackSamples) v *= i / attackSamples
            val remaining = n - i
            if (remaining < releaseSamples) v *= remaining / releaseSamples
            raw[i] = v
            val a = if (v < 0.0) -v else v
            if (a > peak) peak = a
        }
        // Normaliza con headroom si el sonido supera 0.92: evita clipping duro.
        val scale = if (peak > MAX_LEVEL) MAX_LEVEL / peak else 1.0
        val out = ShortArray(n)
        for (i in 0 until n) {
            out[i] = (raw[i] * scale * 32767.0).toInt().coerceIn(-32767, 32767).toShort()
        }
        return out
    }

    /** Nivel máximo tras normalización (headroom ~0,8 dB). */
    private const val MAX_LEVEL = 0.92
}
