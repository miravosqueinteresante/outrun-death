package com.outrundeath.game

import android.content.Context

/**
 * Récord local de puntuación en `SharedPreferences` (clave `best_score`).
 *
 * Solo se consulta al terminar una run (extracción o derrota), nunca en el
 * camino caliente del frame.
 */
class ScoreStore(context: Context) {
    private val prefs =
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    /** Mejor puntuación guardada (0 si aún no hay ninguna). */
    fun loadBest(): Int = prefs.getInt(KEY_BEST, 0)

    /** Guarda `score` si supera el récord local; devuelve `true` si es nuevo récord. */
    fun submit(score: Int): Boolean {
        if (score <= loadBest()) return false
        prefs.edit().putInt(KEY_BEST, score).apply()
        return true
    }

    companion object {
        const val PREFS_NAME = "outrun_death"
        const val KEY_BEST = "best_score"
    }
}
