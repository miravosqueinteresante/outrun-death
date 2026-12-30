package com.outrundeath.game

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import java.util.Locale
import kotlin.math.max

/**
 * HUD minimalista dibujado con Canvas sobre la superficie:
 * - Arriba izquierda: `WAVE`.
 * - Arriba centro: `COMBO xN` + barra de tiempo (3 s).
 * - Arriba derecha: `SCORE`.
 * - Abajo izquierda: `HP %` + estado (`AUTO-FIRE · FOES n`).
 * - Overlay de `GAME OVER` con resumen y `TAP TO RESTART`.
 *
 * Rendimiento: paints reutilizables y strings cacheados (solo se regeneran
 * cuando cambia su valor). El texto usa el glyph cache de Skia: `drawText` con
 * antialiasing resultó más rápido que blitear Bitmaps de texto en Canvas software.
 */
class HudRenderer {
    private val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.WHITE
    }
    private val comboPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.rgb(255, 183, 77)
        textAlign = Paint.Align.CENTER
    }
    private val hpPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
    }
    private val statusPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.NORMAL)
        color = Color.rgb(186, 186, 198)
    }
    private val barBgPaint = Paint().apply { color = Color.argb(110, 255, 255, 255) }
    private val barFgPaint = Paint().apply { color = Color.rgb(255, 109, 0) }
    // Opaco: evita blending a pantalla completa en el compositor software.
    private val overlayPaint = Paint().apply { color = Color.rgb(8, 8, 12) }
    private val overTitlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.rgb(229, 57, 53)
        textAlign = Paint.Align.CENTER
    }
    private val overBodyPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.NORMAL)
        color = Color.WHITE
        textAlign = Paint.Align.CENTER
    }
    private val overHintPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.rgb(255, 183, 77)
        textAlign = Paint.Align.CENTER
    }
    private val comboBar = RectF()

    // Caché de strings (evita crear String cada frame).
    private var cachedWave = Int.MIN_VALUE
    private var waveText = ""
    private var cachedScore = Int.MIN_VALUE
    private var scoreText = ""
    private var cachedCombo = Int.MIN_VALUE
    private var comboText = ""
    private var cachedHp = Int.MIN_VALUE
    private var hpText = ""
    private var cachedFoes = Int.MIN_VALUE
    private var statusText = ""
    private var cachedSummary = Long.MIN_VALUE
    private var summaryText = ""

    fun draw(canvas: Canvas, state: IntArray) {
        val w = canvas.width.toFloat()
        val h = canvas.height.toFloat()
        val wave = state[StateIndex.WAVE]
        val combo = state[StateIndex.COMBO]
        val comboTimer = state[StateIndex.COMBO_TIMER_MS]
        val score = state[StateIndex.SCORE]
        val hp = state[StateIndex.HP]
        val foes = state[StateIndex.ENEMIES_ALIVE]
        val gameOver = state[StateIndex.GAME_OVER] != 0

        if (wave != cachedWave) {
            cachedWave = wave
            waveText = "WAVE $wave"
        }
        if (score != cachedScore) {
            cachedScore = score
            scoreText = String.format(Locale.US, "SCORE %06d", score)
        }
        val multiplier = comboMultiplier(combo)
        if (multiplier != cachedCombo) {
            cachedCombo = multiplier
            comboText = "COMBO x$multiplier"
        }
        if (hp != cachedHp) {
            cachedHp = hp
            hpText = "HP $hp%"
        }
        if (foes != cachedFoes) {
            cachedFoes = foes
            statusText = "AUTO-FIRE · FOES $foes"
        }

        val margin = h * 0.045f
        val textSize = h * 0.048f
        val baseline = margin + textSize

        labelPaint.textSize = textSize
        labelPaint.textAlign = Paint.Align.LEFT
        canvas.drawText(waveText, margin, baseline, labelPaint)
        labelPaint.textAlign = Paint.Align.RIGHT
        canvas.drawText(scoreText, w - margin, baseline, labelPaint)

        comboPaint.textSize = textSize
        canvas.drawText(comboText, w * 0.5f, baseline, comboPaint)
        val barW = h * 0.30f
        val barH = h * 0.014f
        val barLeft = w * 0.5f - barW * 0.5f
        val barTop = baseline + h * 0.014f
        comboBar.set(barLeft, barTop, barLeft + barW, barTop + barH)
        canvas.drawRect(comboBar, barBgPaint)
        val frac = comboBarFraction(combo, comboTimer)
        if (frac > 0f) {
            comboBar.set(barLeft, barTop, barLeft + barW * frac, barTop + barH)
            canvas.drawRect(comboBar, barFgPaint)
        }

        hpPaint.textSize = h * 0.06f
        hpPaint.textAlign = Paint.Align.LEFT
        hpPaint.color = if (hp <= 30) Color.rgb(229, 57, 53) else Color.WHITE
        canvas.drawText(hpText, margin, h - margin, hpPaint)

        // Estado del arma (auto-fire) y enemigos vivos.
        statusPaint.textSize = h * 0.036f
        statusPaint.textAlign = Paint.Align.LEFT
        canvas.drawText(statusText, margin, h - margin - h * 0.066f, statusPaint)

        if (gameOver) {
            canvas.drawRect(0f, 0f, w, h, overlayPaint)
            overTitlePaint.textSize = h * 0.17f
            canvas.drawText("GAME OVER", w * 0.5f, h * 0.42f, overTitlePaint)
            val key = (wave.toLong() shl 32) or (score.toLong() and 0xFFFF_FFFFL)
            if (key != cachedSummary) {
                cachedSummary = key
                summaryText = "WAVE $wave   SCORE $score"
            }
            overBodyPaint.textSize = h * 0.06f
            canvas.drawText(summaryText, w * 0.5f, h * 0.58f, overBodyPaint)
            overHintPaint.textSize = h * 0.055f
            canvas.drawText("TAP TO RESTART", w * 0.5f, h * 0.74f, overHintPaint)
        }
    }

    companion object {
        /** Debe coincidir con `COMBO_TIMEOUT_MS` de `core/src/config.rs`. */
        const val COMBO_TIMEOUT_MS = 3000f

        /** Multiplicador visible: x1 sin cadena, xN con N bajas encadenadas. */
        fun comboMultiplier(combo: Int): Int = max(1, combo)

        /** Fracción [0,1] de la barra de tiempo del combo. */
        fun comboBarFraction(combo: Int, timerMs: Int): Float {
            if (combo <= 0) return 0f
            return (timerMs / COMBO_TIMEOUT_MS).coerceIn(0f, 1f)
        }
    }
}
