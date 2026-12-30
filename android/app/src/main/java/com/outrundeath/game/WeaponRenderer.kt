package com.outrundeath.game

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.sin

/**
 * Game feel de combate dibujado con Canvas:
 * - Viewmodel 2D de escopeta abajo al centro, con retroceso ([StateIndex.RECOIL_MS]).
 * - Fogonazo en la boca de los cañones ([StateIndex.FLASH_MS]).
 * - Hit marker en el centro de la mira ([StateIndex.HIT_MARKER_MS]).
 * - Flash rojo en los bordes al recibir daño ([StateIndex.HURT_FLASH_MS]).
 *
 * Rendimiento: la escopeta en reposo (muchos rects) se pre-renderiza una sola vez
 * en un Bitmap por tamaño de pantalla; cada frame solo se blitea desplazada por el
 * retroceso. El fogonazo y el hit marker solo se dibujan durante sus ventanas
 * breves. Sin alocaciones por frame en régimen estable.
 */
class WeaponRenderer {
    private val gunBody = Paint().apply { color = Color.rgb(34, 34, 44) }
    private val gunDark = Paint().apply { color = Color.rgb(16, 16, 22) }
    private val gunSteel = Paint().apply { color = Color.rgb(76, 76, 92) }
    private val gunHighlight = Paint().apply { color = Color.rgb(130, 130, 152) }
    private val wood = Paint().apply { color = Color.rgb(124, 72, 38) }
    private val woodDark = Paint().apply { color = Color.rgb(84, 46, 24) }
    private val rail = Paint().apply { color = Color.rgb(48, 48, 60) }
    private val flashAmber = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.rgb(255, 170, 40) }
    private val flashWhite = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }
    private val flashCore = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.rgb(255, 240, 150) }
    private val hitPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        color = Color.rgb(255, 240, 180)
    }
    private val hurtPaint = Paint().apply { color = Color.rgb(229, 57, 53) }
    private val flashPath = Path()

    private var gunBitmap: Bitmap? = null
    private var gunH = -1f
    private var gunHalfW = 0
    private var gunTopY = 0f

    fun draw(canvas: Canvas, state: IntArray) {
        val w = canvas.width.toFloat()
        val h = canvas.height.toFloat()
        val flashMs = state[StateIndex.FLASH_MS]
        val recoilMs = state[StateIndex.RECOIL_MS]
        val hitMs = state[StateIndex.HIT_MARKER_MS]
        val hurtMs = state[StateIndex.HURT_FLASH_MS]

        // 1) Flash rojo en bordes si el jugador recibió daño.
        val hurtAlpha = hurtEdgeAlpha(hurtMs)
        if (hurtAlpha > 0) {
            hurtPaint.alpha = hurtAlpha
            val topBottom = h * 0.055f
            val side = w * 0.032f
            canvas.drawRect(0f, 0f, w, topBottom, hurtPaint)
            canvas.drawRect(0f, h - topBottom, w, h, hurtPaint)
            canvas.drawRect(0f, 0f, side, h, hurtPaint)
            canvas.drawRect(w - side, 0f, w, h, hurtPaint)
        }

        // 2) Escopeta pre-renderizada, desplazada por el retroceso.
        val cx = w * 0.5f
        val push = recoilOffsetPx(recoilMs, h)
        val gun = ensureGun(h)
        canvas.drawBitmap(gun, cx - gunHalfW, gunTopY + push, null)
        if (flashMs > 0) {
            drawMuzzleFlash(canvas, cx, h, push, flashMs)
        }

        // 3) Hit marker en el centro de la mira.
        if (hitMs > 0) {
            val cxm = w * 0.5f
            val cym = h * 0.5f
            val inner = h * 0.024f
            val outer = inner + h * 0.030f
            hitPaint.strokeWidth = h * 0.008f
            canvas.drawLine(cxm - outer, cym - outer, cxm - inner, cym - inner, hitPaint)
            canvas.drawLine(cxm + inner, cym - inner, cxm + outer, cym - outer, hitPaint)
            canvas.drawLine(cxm - outer, cym + outer, cxm - inner, cym + inner, hitPaint)
            canvas.drawLine(cxm + inner, cym + inner, cxm + outer, cym + outer, hitPaint)
        }
    }

    /** Pre-renderiza la escopeta en reposo para el tamaño de pantalla actual. */
    private fun ensureGun(h: Float): Bitmap {
        gunBitmap?.let { if (h == gunH) return it }
        gunBitmap?.recycle()
        val barrelHalf = h * 0.092f
        val gap = h * 0.014f
        val barrelTop = h * 0.655f
        val barrelBottom = h * 0.86f
        val pumpHalf = barrelHalf + h * 0.016f
        val pumpTop = h * 0.815f
        val pumpBottom = h * 0.895f
        val bodyHalf = barrelHalf + h * 0.036f
        val bodyTop = h * 0.875f

        gunHalfW = ceil(bodyHalf).toInt() + 2
        gunTopY = barrelTop - 2f
        val height = ceil(h + 4f - gunTopY).toInt()
        val bmp = Bitmap.createBitmap(gunHalfW * 2, height, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        val cx = gunHalfW.toFloat()
        fun y(v: Float) = v - gunTopY

        // Cañones paralelos (izquierdo y derecho).
        c.drawRect(cx - barrelHalf, y(barrelTop), cx - gap, y(barrelBottom), gunSteel)
        c.drawRect(cx + gap, y(barrelTop), cx + barrelHalf, y(barrelBottom), gunSteel)
        // Brillos metálicos.
        c.drawRect(cx - barrelHalf, y(barrelTop), cx - barrelHalf + h * 0.014f, y(barrelBottom), gunHighlight)
        c.drawRect(cx + gap, y(barrelTop), cx + gap + h * 0.014f, y(barrelBottom), gunHighlight)
        // Bocas oscuras.
        c.drawRect(cx - barrelHalf, y(barrelTop), cx - gap, y(barrelTop + h * 0.020f), gunDark)
        c.drawRect(cx + gap, y(barrelTop), cx + barrelHalf, y(barrelTop + h * 0.020f), gunDark)
        // Banda central entre cañones.
        c.drawRect(cx - gap, y(barrelTop + h * 0.03f), cx + gap, y(barrelBottom), rail)

        // Guardamanos de madera.
        c.drawRect(cx - pumpHalf, y(pumpTop), cx + pumpHalf, y(pumpBottom), wood)
        c.drawRect(cx - pumpHalf, y(pumpTop), cx + pumpHalf, y(pumpTop + h * 0.012f), woodDark)
        c.drawRect(cx - pumpHalf, y(pumpBottom - h * 0.012f), cx + pumpHalf, y(pumpBottom), woodDark)
        // Estrías del guardamanos.
        for (i in -2..2) {
            val lineX = cx + i * h * 0.024f
            c.drawRect(lineX, y(pumpTop + h * 0.022f), lineX + h * 0.008f, y(pumpBottom - h * 0.022f), woodDark)
        }

        // Recámara / cuerpo.
        c.drawRect(cx - bodyHalf, y(bodyTop), cx + bodyHalf, y(h + 2f), gunBody)
        c.drawRect(cx - bodyHalf, y(bodyTop), cx + bodyHalf, y(bodyTop + h * 0.016f), gunDark)

        gunBitmap = bmp
        gunH = h
        return bmp
    }

    private fun drawMuzzleFlash(canvas: Canvas, cx: Float, h: Float, push: Float, flashMs: Int) {
        val tipY = h * 0.655f + push
        // Pulso determinista según el timer del fogonazo (sin estado extra).
        val pulse = 0.85f + 0.15f * ((flashMs / 20) and 1).toFloat()
        val outer = h * 0.115f * pulse
        val inner = h * 0.042f * pulse
        val points = 8
        flashPath.reset()
        for (i in 0 until points * 2) {
            val radius = if (i % 2 == 0) outer else inner
            val angle = Math.PI * i / points - Math.PI / 2.0
            val px = cx + (cos(angle) * radius * 1.15).toFloat()
            val py = tipY + (sin(angle) * radius).toFloat()
            if (i == 0) flashPath.moveTo(px, py) else flashPath.lineTo(px, py)
        }
        flashPath.close()
        canvas.drawPath(flashPath, flashAmber)
        canvas.drawCircle(cx, tipY, outer * 0.55f, flashWhite)
        canvas.drawCircle(cx, tipY, inner * 0.9f, flashCore)
    }

    /** Libera el Bitmap de la escopeta (tras detener el hilo de render). */
    fun release() {
        gunBitmap?.recycle()
        gunBitmap = null
        gunH = -1f
    }

    companion object {
        /** Debe coincidir con `SHOT_RECOIL_MS` de `core/src/config.rs`. */
        const val SHOT_RECOIL_MS = 170f

        /** Debe coincidir con `HURT_FLASH_MS` de `core/src/config.rs`. */
        const val HURT_FLASH_MS = 130f

        /** Desplazamiento vertical (px) del arma según el retroceso restante. */
        fun recoilOffsetPx(recoilMs: Int, heightPx: Float): Float {
            val frac = (recoilMs / SHOT_RECOIL_MS).coerceIn(0f, 1f)
            return frac * heightPx * 0.075f
        }

        /** Alpha [0..110] del flash rojo de daño en los bordes. */
        fun hurtEdgeAlpha(hurtMs: Int): Int {
            val frac = (hurtMs / HURT_FLASH_MS).coerceIn(0f, 1f)
            return (frac * 110f).toInt()
        }
    }
}
