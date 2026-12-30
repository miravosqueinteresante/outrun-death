package com.outrundeath.game

import android.content.Context
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager

/**
 * Vibraciones cortas para feedback de combate.
 *
 * Usa `VibratorManager` (API 31+) o `Vibrator` y `VibrationEffect.createOneShot`
 * con amplitud por defecto (respeta la intensidad de vibración del sistema).
 * Si el dispositivo no tiene vibrador o el sistema bloquea la llamada, es no-op.
 */
class Haptics(context: Context) {
    private val vibrator: Vibrator? = try {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val manager = context.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? VibratorManager
            manager?.defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            context.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
        }
    } catch (_: Throwable) {
        null
    }

    private val available: Boolean = try {
        vibrator?.hasVibrator() == true
    } catch (_: Throwable) {
        false
    }

    /** Pulso corto de `durationMs` milisegundos. */
    fun pulse(durationMs: Long) {
        if (!available) return
        val v = vibrator ?: return
        try {
            v.vibrate(VibrationEffect.createOneShot(durationMs, VibrationEffect.DEFAULT_AMPLITUDE))
        } catch (_: SecurityException) {
            // Permiso VIBRATE ausente o política del dispositivo: ignorar.
        } catch (_: IllegalStateException) {
            // Vibrator no disponible en este contexto.
        } catch (_: UnsupportedOperationException) {
        }
    }
}
