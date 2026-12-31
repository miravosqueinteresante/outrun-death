package com.outrundeath.game

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.sin

/**
 * Minimapa radar circular (abajo, a la izquierda del arma para no tapar la escopeta):
 * - Jugador en el centro: triángulo verde apuntando hacia arriba (= hacia donde mira).
 * - Enemigos (Imp/Ojo) en rojo, barriles en naranja, orbes en verde claro.
 * - Salida (kind 4): rombo verde con borde ámbar; se fija al borde si queda lejos.
 * - Alcance [RANGE_CELLS]; los blips más lejanos se fijan al borde del radar.
 *
 * Datos desde Rust vía `GameBridge.nativeRadar(radar)`:
 * [px, py, angle, count, (x, y, kind) * count].
 *
 * Rendimiento: la base estática (disco + anillos) se cachea en un Bitmap que solo
 * se regenera al cambiar de tamaño; blips y jugador se dibujan sin antialiasing
 * (estilo retro y mucho más baratos en Canvas software). Cero alocaciones por frame.
 */
class RadarRenderer {
    private val bgPaint = Paint().apply {
        style = Paint.Style.FILL
        color = Color.rgb(10, 10, 16)
    }
    private val innerRingPaint = Paint().apply {
        style = Paint.Style.STROKE
        color = Color.rgb(46, 46, 58)
    }
    private val rimPaint = Paint().apply {
        style = Paint.Style.STROKE
        color = Color.rgb(204, 204, 216)
    }
    private val enemyPaint = Paint().apply {
        style = Paint.Style.FILL
        color = Color.rgb(240, 60, 56)
    }
    private val barrelPaint = Paint().apply {
        style = Paint.Style.FILL
        color = Color.rgb(255, 122, 0)
    }
    private val orbPaint = Paint().apply {
        style = Paint.Style.FILL
        color = Color.rgb(96, 230, 140)
    }
    private val exitPaint = Paint().apply {
        style = Paint.Style.FILL
        color = Color.rgb(45, 255, 138)
    }
    private val exitOutlinePaint = Paint().apply {
        style = Paint.Style.STROKE
        color = Color.rgb(255, 176, 32)
    }
    private val playerPaint = Paint().apply {
        style = Paint.Style.FILL
        color = Color.rgb(0, 255, 120)
    }
    private val playerOutlinePaint = Paint().apply {
        style = Paint.Style.STROKE
        color = Color.rgb(6, 14, 10)
    }
    private val playerPath = Path()
    private val exitPath = Path()

    private var baseBitmap: Bitmap? = null
    private var baseSize = 0
    private val scratch = FloatArray(2)

    fun draw(canvas: Canvas, radar: FloatArray, cx: Float, cy: Float, radius: Float, h: Float) {
        val rimStroke = max(2f, h * 0.008f)
        val needed = ceil(radius * 2f + rimStroke * 2f + 2f).toInt()
        val base = ensureBase(needed, radius, rimStroke, h)
        canvas.drawBitmap(base, cx - needed * 0.5f, cy - needed * 0.5f, null)

        val px = radar[0]
        val py = radar[1]
        val angle = radar[2]
        val count = radar[3].toInt().coerceIn(0, MAX_BLIPS)
        val cosA = cos(angle.toDouble())
        val sinA = sin(angle.toDouble())
        val scale = radius / RANGE_CELLS
        val blipPx = h * 0.0115f
        var hasExit = false
        var exitBx = 0f
        var exitBy = 0f

        for (i in 0 until count) {
            val baseIdx = 4 + i * 3
            val dx = radar[baseIdx] - px
            val dy = radar[baseIdx + 1] - py
            val kind = radar[baseIdx + 2].toInt()
            val forward = (dx * cosA + dy * sinA).toFloat()
            val right = (-dx * sinA + dy * cosA).toFloat()
            clampToRange(forward, right, RANGE_CELLS, scratch)
            val bx = cx + scratch[0] * scale
            val by = cy + scratch[1] * scale
            when (kind) {
                KIND_EXIT -> {
                    // La salida se dibuja al final para que ningún blip la tape.
                    hasExit = true
                    exitBx = bx
                    exitBy = by
                }
                KIND_BARREL -> canvas.drawCircle(bx, by, blipPx * 1.15f, barrelPaint)
                KIND_ORB -> canvas.drawCircle(bx, by, blipPx * 0.70f, orbPaint)
                else -> canvas.drawCircle(bx, by, blipPx, enemyPaint)
            }
        }

        if (hasExit) {
            val s = blipPx * 1.65f
            exitPath.reset()
            exitPath.moveTo(exitBx, exitBy - s)
            exitPath.lineTo(exitBx + s * 0.82f, exitBy)
            exitPath.lineTo(exitBx, exitBy + s)
            exitPath.lineTo(exitBx - s * 0.82f, exitBy)
            exitPath.close()
            canvas.drawPath(exitPath, exitPaint)
            exitOutlinePaint.strokeWidth = max(2f, h * 0.003f)
            canvas.drawPath(exitPath, exitOutlinePaint)
        }
    }

    /** Crea (o reutiliza) el Bitmap de la base estática del radar (disco, anillos y jugador). */
    private fun ensureBase(size: Int, radius: Float, rimStroke: Float, h: Float): Bitmap {
        baseBitmap?.let { if (baseSize == size) return it }
        baseBitmap?.recycle()
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val bc = Canvas(bmp)
        val c = size * 0.5f
        bc.drawCircle(c, c, radius, bgPaint)
        innerRingPaint.strokeWidth = max(2f, h * 0.0035f)
        bc.drawCircle(c, c, radius * 0.5f, innerRingPaint)
        rimPaint.strokeWidth = rimStroke
        bc.drawCircle(c, c, radius, rimPaint)

        // Jugador: triángulo verde apuntando hacia arriba en el centro (siempre estático).
        val s = h * 0.0115f * 1.7f
        playerPath.reset()
        playerPath.moveTo(c, c - s)
        playerPath.lineTo(c + s * 0.82f, c + s * 0.8f)
        playerPath.lineTo(c, c + s * 0.35f)
        playerPath.lineTo(c - s * 0.82f, c + s * 0.8f)
        playerPath.close()
        bc.drawPath(playerPath, playerPaint)
        playerOutlinePaint.strokeWidth = max(2f, h * 0.003f)
        bc.drawPath(playerPath, playerOutlinePaint)

        baseBitmap = bmp
        baseSize = size
        return bmp
    }

    /** Libera el Bitmap cacheado (llamar al destruir la superficie). */
    fun release() {
        baseBitmap?.recycle()
        baseBitmap = null
        baseSize = 0
    }

    companion object {
        const val RANGE_CELLS = 9f
        const val MAX_BLIPS = 32
        const val KIND_BARREL = 2
        const val KIND_ORB = 3
        const val KIND_EXIT = 4

        /**
         * Proyecta un desplazamiento relativo al jugador (dx, dy en celdas) al marco
         * del radar: `out[0]` = derecha en pantalla, `out[1]` = arriba (adelante).
         */
        fun project(dx: Float, dy: Float, angleRad: Float, out: FloatArray) {
            val cosA = cos(angleRad.toDouble())
            val sinA = sin(angleRad.toDouble())
            val forward = dx * cosA + dy * sinA
            val right = -dx * sinA + dy * cosA
            out[0] = right.toFloat()
            out[1] = (-forward).toFloat()
        }

        /** Proyecta y fija la distancia a `rangeCells` (los blips lejanos quedan en el borde). */
        fun projectClamped(
            dx: Float,
            dy: Float,
            angleRad: Float,
            rangeCells: Float,
            out: FloatArray,
        ) {
            project(dx, dy, angleRad, out)
            clampScreenVector(out[0], -out[1], rangeCells, out)
        }

        /**
         * Fija (right, forward) al radio `rangeCells` y escribe en `out`
         * `[derecha, arriba]` del radar.
         */
        fun clampToRange(forward: Float, right: Float, rangeCells: Float, out: FloatArray) {
            clampScreenVector(right, forward, rangeCells, out)
        }

        private fun clampScreenVector(right: Float, forward: Float, rangeCells: Float, out: FloatArray) {
            val dist = hypot(forward, right)
            if (dist > rangeCells && dist > 1e-6f) {
                val k = rangeCells / dist
                out[0] = right * k
                out[1] = -forward * k
            } else {
                out[0] = right
                out[1] = -forward
            }
        }
    }
}
