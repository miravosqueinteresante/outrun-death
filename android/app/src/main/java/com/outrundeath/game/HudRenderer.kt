package com.outrundeath.game

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import java.util.Locale
import kotlin.math.max

/**
 * HUD v0.3 dibujado con Canvas sobre la superficie:
 * - Arriba izquierda: `SECTOR n/5` + `FUEGO x.x s` (ETA hasta el muro) con barra
 *   referida a 6 s; solo se pinta en rojo crítico con ETA < 1,5 s.
 * - Arriba centro: `COMBO xN` + barra de tiempo (3 s).
 * - Arriba derecha: `SCORE`.
 * - Banner diegético de S1 durante 1,2 s: «CORRE → LLEGA A LA SALIDA» /
 *   «El fuego viene de atrás».
 * - Abajo izquierda: `HP %` + estado del arma (`SHELLS READY`/`SHELLS PUMPING`).
 * - Overlays de fin: `EXTRACTION` (verde) o `GAME OVER` + causa (`BURNED`/`KILLED`)
 *   con SECTOR, SCORE, TIME, KILLS, RANK, BEST y `TAP TO RESTART`.
 *
 * Rendimiento: paints reutilizables y strings cacheados (solo se regeneran
 * cuando cambia su valor). Cero alocaciones por frame en régimen estable.
 */
class HudRenderer {
    private val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.WHITE
    }
    private val deathPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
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
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        textAlign = Paint.Align.LEFT
    }
    private val barBgPaint = Paint().apply { color = Color.argb(110, 255, 255, 255) }
    private val comboBarPaint = Paint().apply { color = Color.rgb(255, 109, 0) }
    private val wallBarPaint = Paint().apply { color = Color.rgb(229, 57, 53) }
    // Opaco: evita blending a pantalla completa en el compositor.
    private val overlayPaint = Paint().apply { color = Color.rgb(8, 8, 12) }
    private val overTitlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        textAlign = Paint.Align.CENTER
    }
    private val overSubPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.rgb(255, 183, 77)
        textAlign = Paint.Align.CENTER
    }
    private val overBodyPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.NORMAL)
        color = Color.WHITE
        textAlign = Paint.Align.CENTER
    }
    private val overRankPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.rgb(255, 183, 77)
        textAlign = Paint.Align.CENTER
    }
    private val overHintPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.rgb(255, 183, 77)
        textAlign = Paint.Align.CENTER
    }
    private val bannerBgPaint = Paint().apply { color = Color.argb(148, 8, 8, 12) }
    private val bannerTitlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.rgb(255, 214, 120)
        textAlign = Paint.Align.CENTER
    }
    private val bannerSubPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.rgb(240, 240, 246)
        textAlign = Paint.Align.CENTER
    }
    private val comboBar = RectF()
    private val wallBar = RectF()
    private val bannerRect = RectF()

    // Caché de strings (evita crear String cada frame).
    private var cachedSector = Int.MIN_VALUE
    private var sectorText = ""
    private var cachedWallEtaTenths = Int.MIN_VALUE
    private var wallText = ""
    private var cachedPumping = Int.MIN_VALUE
    private var statusText = ""
    private var cachedScore = Int.MIN_VALUE
    private var scoreText = ""
    private var cachedCombo = Int.MIN_VALUE
    private var comboText = ""
    private var cachedHp = Int.MIN_VALUE
    private var hpText = ""
    private var cachedSubKey = Int.MIN_VALUE
    private var endSubText = ""
    private var cachedKills = Int.MIN_VALUE
    private var killsText = ""
    private var cachedElapsed = Int.MIN_VALUE
    private var timeText = ""
    private var cachedRank: String? = null
    private var rankText = ""
    private var cachedBestKey = Long.MIN_VALUE
    private var bestText = ""

    fun draw(canvas: Canvas, state: IntArray, bestScore: Int = 0, newBest: Boolean = false) {
        val w = canvas.width.toFloat()
        val h = canvas.height.toFloat()
        val gameOver = state[StateIndex.GAME_OVER] != 0
        val extracted = state[StateIndex.EXTRACTED] != 0
        if (gameOver || extracted) {
            drawEndScreen(canvas, w, h, state, bestScore, newBest)
        } else {
            drawLive(canvas, w, h, state)
        }
    }

    private fun drawLive(canvas: Canvas, w: Float, h: Float, state: IntArray) {
        val sector = state[StateIndex.SECTOR]
        val combo = state[StateIndex.COMBO]
        val comboTimer = state[StateIndex.COMBO_TIMER_MS]
        val score = state[StateIndex.SCORE]
        val hp = state[StateIndex.HP]
        val cooldown = state[StateIndex.FIRE_COOLDOWN_MS]
        val wallEtaMs = state[StateIndex.WALL_ETA_MS]
        val elapsedDs = state[StateIndex.ELAPSED_DS]

        if (sector != cachedSector) {
            cachedSector = sector
            sectorText = "SECTOR $sector/$SECTORS_PER_RUN"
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
        // Se cachea por décimas para no crear String en cada frame.
        val etaTenths = (wallEtaMs.coerceAtLeast(0) + 50) / 100
        if (etaTenths != cachedWallEtaTenths) {
            cachedWallEtaTenths = etaTenths
            wallText = String.format(Locale.US, "FUEGO %.1f s", etaTenths / 10f)
        }
        val pumping = if (cooldown > 0) 1 else 0
        if (pumping != cachedPumping) {
            cachedPumping = pumping
            statusText = if (pumping == 1) "SHELLS PUMPING" else "SHELLS READY"
        }

        val margin = h * 0.045f
        val textSize = h * 0.048f
        val baseline = margin + textSize

        labelPaint.textSize = textSize
        labelPaint.textAlign = Paint.Align.LEFT
        canvas.drawText(sectorText, margin, baseline, labelPaint)
        labelPaint.textAlign = Paint.Align.RIGHT
        canvas.drawText(scoreText, w - margin, baseline, labelPaint)

        comboPaint.textSize = textSize
        canvas.drawText(comboText, w * 0.5f, baseline, comboPaint)
        val comboW = h * 0.30f
        val comboH = h * 0.014f
        val comboLeft = w * 0.5f - comboW * 0.5f
        val comboTop = baseline + h * 0.014f
        comboBar.set(comboLeft, comboTop, comboLeft + comboW, comboTop + comboH)
        canvas.drawRect(comboBar, barBgPaint)
        val frac = comboBarFraction(combo, comboTimer)
        if (frac > 0f) {
            comboBar.set(comboLeft, comboTop, comboLeft + comboW * frac, comboTop + comboH)
            canvas.drawRect(comboBar, comboBarPaint)
        }

        // Muro de muerte: ETA en segundos + barra referida a 6 s.
        // Crítico solo con ETA < 1,5 s (en S1 se nace con ~6 s: sin rojo permanente).
        val critical = wallIsCritical(wallEtaMs)
        val deathSize = h * 0.038f
        val deathY = baseline + deathSize + h * 0.018f
        deathPaint.textSize = deathSize
        deathPaint.textAlign = Paint.Align.LEFT
        deathPaint.color = if (critical) {
            Color.rgb(255, 90, 69)
        } else {
            Color.rgb(255, 109, 0)
        }
        canvas.drawText(wallText, margin, deathY, deathPaint)
        val wallW = h * 0.28f
        val wallH = h * 0.016f
        val wallTop = deathY + h * 0.012f
        wallBar.set(margin, wallTop, margin + wallW, wallTop + wallH)
        canvas.drawRect(wallBar, barBgPaint)
        val danger = wallBarFraction(wallEtaMs)
        if (danger > 0f) {
            wallBarPaint.color = if (critical) Color.rgb(229, 57, 53) else Color.rgb(255, 109, 0)
            wallBar.set(margin, wallTop, margin + wallW * danger, wallTop + wallH)
            canvas.drawRect(wallBar, wallBarPaint)
        }

        if (showStartBanner(sector, elapsedDs)) {
            drawStartBanner(canvas, w, h)
        }

        hpPaint.textSize = h * 0.06f
        hpPaint.textAlign = Paint.Align.LEFT
        hpPaint.color = if (hp <= 30) Color.rgb(229, 57, 53) else Color.WHITE
        canvas.drawText(hpText, margin, h - margin, hpPaint)

        // Estado de la escopeta (READY / PUMPING durante el cooldown de 600 ms).
        statusPaint.textSize = h * 0.036f
        statusPaint.color = if (pumping == 1) Color.rgb(255, 176, 32) else Color.rgb(160, 230, 190)
        canvas.drawText(statusText, margin, h - margin - h * 0.066f, statusPaint)
    }

    /** Banner diegético de S1: objetivo y aviso del muro, sin tapar la acción. */
    private fun drawStartBanner(canvas: Canvas, w: Float, h: Float) {
        val bw = w * 0.74f
        val bh = h * 0.21f
        val left = (w - bw) * 0.5f
        val top = h * 0.27f
        bannerRect.set(left, top, left + bw, top + bh)
        canvas.drawRect(bannerRect, bannerBgPaint)
        bannerTitlePaint.textSize = h * 0.060f
        canvas.drawText(BANNER_TITLE, w * 0.5f, top + bh * 0.44f, bannerTitlePaint)
        bannerSubPaint.textSize = h * 0.040f
        canvas.drawText(BANNER_SUBTITLE, w * 0.5f, top + bh * 0.80f, bannerSubPaint)
    }

    private fun drawEndScreen(
        canvas: Canvas,
        w: Float,
        h: Float,
        state: IntArray,
        bestScore: Int,
        newBest: Boolean,
    ) {
        val extracted = state[StateIndex.EXTRACTED] != 0
        val sector = state[StateIndex.SECTOR]
        val score = state[StateIndex.SCORE]
        val kills = state[StateIndex.KILLS]
        val elapsedDs = state[StateIndex.ELAPSED_DS]
        val cause = state[StateIndex.DEATH_CAUSE]

        if (score != cachedScore) {
            cachedScore = score
            scoreText = String.format(Locale.US, "SCORE %06d", score)
        }
        if (kills != cachedKills) {
            cachedKills = kills
            killsText = "KILLS $kills"
        }
        if (elapsedDs != cachedElapsed) {
            cachedElapsed = elapsedDs
            timeText = "TIME " + formatTime(elapsedDs)
        }
        val rank = rankFor(score)
        if (rank != cachedRank) {
            cachedRank = rank
            rankText = "RANK $rank"
        }
        val bestKey = (bestScore.toLong() shl 1) or (if (newBest) 1L else 0L)
        if (bestKey != cachedBestKey) {
            cachedBestKey = bestKey
            bestText = String.format(Locale.US, "BEST %06d", bestScore) +
                if (newBest) "  NEW BEST" else ""
        }
        val subKey = (sector shl 8) or (cause shl 4) or (if (extracted) 1 else 0)
        if (subKey != cachedSubKey) {
            cachedSubKey = subKey
            val causeLabel = deathCauseLabel(cause)
            endSubText = when {
                extracted -> "SECTOR $sector/$SECTORS_PER_RUN"
                causeLabel.isNotEmpty() -> "$causeLabel · SECTOR $sector/$SECTORS_PER_RUN"
                else -> "SECTOR $sector/$SECTORS_PER_RUN"
            }
        }

        canvas.drawRect(0f, 0f, w, h, overlayPaint)

        overTitlePaint.textSize = h * 0.15f
        overTitlePaint.color = if (extracted) EXTRACT_GREEN else Color.rgb(229, 57, 53)
        canvas.drawText(
            if (extracted) "EXTRACTION" else "GAME OVER",
            w * 0.5f,
            h * 0.26f,
            overTitlePaint,
        )

        overSubPaint.textSize = h * 0.06f
        overSubPaint.color = when {
            extracted -> Color.rgb(255, 176, 32)
            cause == DeathCause.BURNED -> Color.rgb(255, 109, 0)
            else -> Color.rgb(255, 90, 69)
        }
        canvas.drawText(endSubText, w * 0.5f, h * 0.355f, overSubPaint)

        val bodySize = h * 0.058f
        val step = h * 0.075f
        val firstY = h * 0.47f
        overBodyPaint.textSize = bodySize
        canvas.drawText(scoreText, w * 0.5f, firstY, overBodyPaint)
        canvas.drawText(timeText, w * 0.5f, firstY + step, overBodyPaint)
        canvas.drawText(killsText, w * 0.5f, firstY + step * 2f, overBodyPaint)
        overRankPaint.textSize = h * 0.066f
        canvas.drawText(rankText, w * 0.5f, firstY + step * 3f, overRankPaint)
        overBodyPaint.textSize = bodySize
        overBodyPaint.color = if (newBest) Color.rgb(255, 183, 77) else Color.WHITE
        canvas.drawText(bestText, w * 0.5f, firstY + step * 4f, overBodyPaint)

        overHintPaint.textSize = h * 0.055f
        canvas.drawText("TAP TO RESTART", w * 0.5f, h * 0.905f, overHintPaint)
    }

    companion object {
        /** Debe coincidir con `COMBO_TIMEOUT_MS` de `core/src/config.rs`. */
        const val COMBO_TIMEOUT_MS = 3000f
        const val SECTORS_PER_RUN = 5

        /** Referencia (ms) de la barra de ETA del muro: 6 s = barra vacía, 0 s = llena. */
        const val WALL_BAR_REFERENCE_MS = 6000

        /** ETA (ms) por debajo de la cual el muro se considera crítico (rojo). */
        const val WALL_CRITICAL_ETA_MS = 1500

        /** Duración del banner diegético de S1 en décimas de segundo (1,2 s). */
        private const val START_BANNER_DS = 12

        private const val BANNER_TITLE = "CORRE \u2192 LLEGA A LA SALIDA"
        private const val BANNER_SUBTITLE = "El fuego viene de atrás"

        /** Distancia (en centésimas de celda) por debajo de la cual el muro es peligro crítico (v0.2, legado). */
        const val DANGER_DISTANCE_X100 = 250

        /** Distancia a la que la barra de peligro del muro está vacía (llena = muro encima, v0.2 legado). */
        const val WALL_BAR_MAX_DISTANCE_X100 = 400

        private const val EXTRACT_GREEN = 0xFF2DFF8A.toInt()

        /** Multiplicador visible: x1 sin cadena, xN con N bajas encadenadas. */
        fun comboMultiplier(combo: Int): Int = max(1, combo)

        /** Fracción [0,1] de la barra de tiempo del combo. */
        fun comboBarFraction(combo: Int, timerMs: Int): Float {
            if (combo <= 0) return 0f
            return (timerMs / COMBO_TIMEOUT_MS).coerceIn(0f, 1f)
        }

        /** Rango sobre la puntuación final: D < 2000, C < 3500, B < 5500, A < 8000, S ≥ 8000. */
        fun rankFor(score: Int): String = when {
            score < 2000 -> "D"
            score < 3500 -> "C"
            score < 5500 -> "B"
            score < 8000 -> "A"
            else -> "S"
        }

        /** Tiempo en décimas de segundo formateado como `M:SS.d` (p. ej. `1:02.3`). */
        fun formatTime(elapsedDs: Int): String {
            val ds = elapsedDs.coerceAtLeast(0)
            val minutes = ds / 600
            val seconds = (ds % 600) / 10
            val tenths = ds % 10
            return String.format(Locale.US, "%d:%02d.%d", minutes, seconds, tenths)
        }

        /** Fracción [0,1] de la barra de peligro del muro (1 = muro encima, fórmula v0.2 legado). */
        fun dangerFraction(wallDistX100: Int): Float {
            val dist = wallDistX100.coerceAtLeast(0).toFloat()
            return (1f - dist / WALL_BAR_MAX_DISTANCE_X100).coerceIn(0f, 1f)
        }

        /**
         * Fracción [0,1] de la barra de ETA: 1 cuando el muro alcanza al jugador
         * (ETA 0) y 0 cuando faltan ≥ 6 s. La barra "llena" sigue siendo peligro.
         */
        fun wallBarFraction(etaMs: Int): Float {
            val eta = etaMs.coerceAtLeast(0).toFloat()
            return (1f - eta / WALL_BAR_REFERENCE_MS).coerceIn(0f, 1f)
        }

        /** Estado crítico del muro: solo con ETA estrictamente menor que 1,5 s. */
        fun wallIsCritical(etaMs: Int): Boolean = etaMs < WALL_CRITICAL_ETA_MS

        /** El banner de bienvenida solo se muestra al inicio del sector 1 (1,2 s). */
        fun showStartBanner(sector: Int, elapsedDs: Int): Boolean =
            sector == 1 && elapsedDs in 0 until START_BANNER_DS

        /** Etiqueta visible de la causa de derrota (`state[17]`). */
        fun deathCauseLabel(cause: Int): String = when (cause) {
            DeathCause.KILLED -> "KILLED"
            DeathCause.BURNED -> "BURNED"
            else -> ""
        }

        /** Estado de la escopeta según el cooldown de disparo. */
        fun pumpStatus(fireCooldownMs: Int): String = if (fireCooldownMs > 0) "PUMPING" else "READY"
    }
}
