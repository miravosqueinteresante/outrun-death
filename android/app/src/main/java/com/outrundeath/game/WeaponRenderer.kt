package com.outrundeath.game

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import kotlin.math.PI
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin

/**
 * Game feel de combate dibujado con Canvas:
 * - Viewmodel 2D de escopeta de corredera en perspectiva (cañones convergentes,
 *   recámara metálica, bomba de madera, guantes oscuros y antebrazos), pre-renderizado
 *   en dos Bitmaps: cuerpo y bomba+mano izquierda (para animar el bombeo).
 * - Retroceso ([StateIndex.RECOIL_MS]) y bombeo durante el cooldown ([StateIndex.FIRE_COOLDOWN_MS]).
 * - Fogonazo en capas y humo ([StateIndex.FLASH_MS] + edad del disparo).
 * - Retícula central siempre visible (4 ticks + punto) e hit marker ([StateIndex.HIT_MARKER_MS]).
 * - Flash rojo en bordes al recibir daño ([StateIndex.HURT_FLASH_MS]) o con el muro cerca.
 *
 * Rendimiento: los Bitmaps se regeneran solo al cambiar la altura de pantalla; cada
 * frame solo blitea 2 Bitmaps y dibuja piezas breves. Sin alocaciones por frame.
 */
class WeaponRenderer {
    private val hurtPaint = Paint().apply { color = Color.rgb(229, 57, 53) }
    private val flashOuterPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(215, 255, 96, 20)
    }
    private val flashMidPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(255, 176, 32)
    }
    private val flashCorePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(255, 248, 214)
    }
    private val smokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(176, 174, 186)
    }
    private val reticlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = Color.argb(205, 255, 255, 255)
    }
    private val reticleShadowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = Color.argb(130, 0, 0, 0)
    }
    private val reticleDotPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        color = Color.argb(225, 255, 255, 255)
    }
    private val hitPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        color = Color.rgb(255, 240, 180)
    }
    private val flashPath = Path()
    private val flashInnerPath = Path()

    private var gunBitmap: Bitmap? = null
    private var gunH = -1f
    private var gunHalfW = 0
    private var gunTopY = 0f

    private var pumpBitmap: Bitmap? = null
    private var pumpH = -1f
    private var pumpHalfW = 0
    private var pumpTopY = 0f

    fun draw(canvas: Canvas, state: IntArray) {
        val w = canvas.width.toFloat()
        val h = canvas.height.toFloat()
        val flashMs = state[StateIndex.FLASH_MS]
        val recoilMs = state[StateIndex.RECOIL_MS]
        val hitMs = state[StateIndex.HIT_MARKER_MS]
        val hurtMs = state[StateIndex.HURT_FLASH_MS]
        val cooldownMs = state[StateIndex.FIRE_COOLDOWN_MS]
        val wallEtaMs = state[StateIndex.WALL_ETA_MS]
        val pelletsHit = state[StateIndex.PELLETS_HIT]

        // 1) Flash rojo en bordes: daño recibido o muro a menos de 1,5 s de impacto.
        val hurtAlpha = max(hurtEdgeAlpha(hurtMs), wallDangerAlpha(wallEtaMs))
        if (hurtAlpha > 0) {
            hurtPaint.alpha = hurtAlpha
            val topBottom = h * 0.055f
            val side = w * 0.032f
            canvas.drawRect(0f, 0f, w, topBottom, hurtPaint)
            canvas.drawRect(0f, h - topBottom, w, h, hurtPaint)
            canvas.drawRect(0f, 0f, side, h, hurtPaint)
            canvas.drawRect(w - side, 0f, w, h, hurtPaint)
        }

        // 2) Escopeta: cuerpo + bomba/hande izquierda, desplazados por retroceso y bombeo.
        val cx = w * 0.5f
        val anchorX = cx + h * GUN_ANCHOR_OFFSET
        val recoil = recoilOffsetPx(recoilMs, h)
        val pump = pumpOffsetPx(cooldownMs, h)
        val gun = ensureGun(h)
        canvas.drawBitmap(gun, anchorX - gunHalfW, gunTopY + recoil, null)
        val pumpBmp = ensurePump(h)
        canvas.drawBitmap(pumpBmp, anchorX - pumpHalfW, pumpTopY + recoil + pump, null)

        // 3) Humo y fogonazo en la boca de los cañones.
        val muzzleX = anchorX + MUZZLE_LOCAL_X * h
        val muzzleY = MUZZLE_LOCAL_Y * h + recoil
        drawSmoke(canvas, muzzleX, muzzleY, h, cooldownMs)
        if (flashMs > 0) {
            drawMuzzleFlash(canvas, muzzleX, muzzleY, h, flashMs)
        }

        // 4) Retícula central + hit marker (escala con el nº de perdigones que impactaron).
        drawReticle(canvas, cx, h * 0.5f, h, hitMs, pelletsHit)
    }

    // ------------------------------------------------------------------ armas

    /** Pre-renderiza cuerpo de la escopeta, recámara, culata y mano derecha. */
    private fun ensureGun(h: Float): Bitmap {
        gunBitmap?.let { if (h == gunH) return it }
        gunBitmap?.recycle()
        val halfW = ceil(h * GUN_HALF_W_FRACTION).toInt() + 2
        val topY = h * GUN_TOP_FRACTION
        val height = ceil(h + 4f - topY).toInt()
        val bmp = Bitmap.createBitmap(halfW * 2, height, Bitmap.Config.ARGB_8888)
        val cv = Canvas(bmp)
        val ox = halfW.toFloat()

        fun X(lx: Float): Float = ox + lx * h
        fun Y(ly: Float): Float = ly * h - topY
        fun quad(paint: Paint, x1: Float, y1: Float, x2: Float, y2: Float, x3: Float, y3: Float, x4: Float, y4: Float) {
            val p = Path()
            p.moveTo(X(x1), Y(y1))
            p.lineTo(X(x2), Y(y2))
            p.lineTo(X(x3), Y(y3))
            p.lineTo(X(x4), Y(y4))
            p.close()
            cv.drawPath(p, paint)
        }
        fun rrect(paint: Paint, l: Float, t: Float, r: Float, b: Float, radius: Float) {
            val rect = RectF(X(l), Y(t), X(r), Y(b))
            cv.drawRoundRect(rect, radius * h, radius * h, paint)
        }
        fun circle(paint: Paint, lx: Float, ly: Float, radius: Float) {
            cv.drawCircle(X(lx), Y(ly), radius * h, paint)
        }
        fun fill(color: Int): Paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            this.color = color
            style = Paint.Style.FILL
        }

        val steelDark = fill(Color.rgb(24, 24, 32))
        val steelBase = fill(Color.rgb(58, 58, 74))
        val steelMid = fill(Color.rgb(76, 76, 94))
        val steelLight = fill(Color.rgb(154, 154, 178))
        val steelHi = fill(Color.rgb(214, 214, 228))
        val steelBody = fill(Color.rgb(36, 36, 48))
        val panel = fill(Color.rgb(48, 48, 62))
        val hole = fill(Color.rgb(8, 8, 11))
        val woodBase = fill(Color.rgb(138, 79, 38))
        val woodDark = fill(Color.rgb(92, 47, 20))
        val woodHi = fill(Color.rgb(196, 128, 70))
        val glove = fill(Color.rgb(40, 36, 48))
        val gloveHi = fill(Color.rgb(92, 86, 108))
        val gloveDark = fill(Color.rgb(18, 16, 24))
        val sleeve = fill(Color.rgb(72, 56, 46))
        val sleeveDark = fill(Color.rgb(44, 32, 26))
        val cuff = fill(Color.rgb(112, 86, 62))
        val amber = fill(Color.rgb(255, 176, 32))
        val white = fill(Color.rgb(255, 255, 255))

        val tipY = 0.665f
        val baseY = 0.865f
        val tx = -0.060f
        val bx = 0.020f

        // Cañones dobles en perspectiva (convergen hacia la boca, cerca del centro).
        quad(steelBase, tx - 0.034f, tipY, tx - 0.010f, tipY, bx - 0.026f, baseY, bx - 0.090f, baseY)
        quad(steelBase, tx + 0.010f, tipY, tx + 0.034f, tipY, bx + 0.090f, baseY, bx + 0.026f, baseY)
        // Brillos metálicos en el borde izquierdo de cada cañón.
        quad(steelLight, tx - 0.034f, tipY, tx - 0.026f, tipY, bx - 0.068f, baseY, bx - 0.090f, baseY)
        quad(steelLight, tx + 0.010f, tipY, tx + 0.018f, tipY, bx + 0.046f, baseY, bx + 0.026f, baseY)
        // Sombras en el borde derecho.
        quad(steelDark, tx - 0.017f, tipY, tx - 0.010f, tipY, bx - 0.026f, baseY, bx - 0.046f, baseY)
        quad(steelDark, tx + 0.027f, tipY, tx + 0.034f, tipY, bx + 0.090f, baseY, bx + 0.068f, baseY)
        // Guía superior entre cañones.
        quad(steelDark, tx - 0.008f, tipY, tx + 0.008f, tipY, bx + 0.022f, baseY, bx - 0.022f, baseY)
        quad(steelMid, tx - 0.006f, tipY, tx - 0.002f, tipY, bx - 0.006f, baseY, bx - 0.016f, baseY)

        // Bocas de los cañones (aros metálicos + orificio oscuro).
        for (mx in floatArrayOf(tx - 0.022f, tx + 0.022f)) {
            circle(steelMid, mx, tipY + 0.007f, 0.017f)
            circle(steelBase, mx, tipY + 0.007f, 0.0135f)
            circle(hole, mx, tipY + 0.007f, 0.0095f)
            circle(steelHi, mx - 0.006f, tipY + 0.001f, 0.0025f)
        }
        // Punto de mira: poste + bead ámbar.
        rrect(steelLight, tx - 0.003f, 0.646f, tx + 0.003f, 0.662f, 0.0015f)
        circle(amber, tx, 0.643f, 0.0070f)
        circle(white, tx - 0.002f, 0.641f, 0.0024f)

        // Recámara metálica (bloque grande en primer plano).
        quad(steelBody, -0.105f, 0.845f, 0.100f, 0.845f, 0.215f, 1.055f, -0.175f, 1.055f)
        quad(steelLight, -0.105f, 0.845f, 0.100f, 0.845f, 0.108f, 0.856f, -0.111f, 0.856f)
        quad(steelMid, -0.105f, 0.845f, -0.097f, 0.845f, -0.164f, 1.055f, -0.175f, 1.055f)
        quad(steelDark, 0.100f, 0.845f, 0.110f, 0.858f, 0.222f, 1.055f, 0.215f, 1.055f)
        // Panel lateral de la recámara.
        quad(panel, -0.080f, 0.868f, 0.070f, 0.868f, 0.138f, 1.020f, -0.116f, 1.020f)
        quad(steelMid, -0.080f, 0.868f, 0.070f, 0.868f, 0.075f, 0.876f, -0.086f, 0.876f)
        // Ventana de expulsión.
        quad(hole, 0.010f, 0.880f, 0.078f, 0.880f, 0.094f, 0.921f, 0.022f, 0.921f)
        quad(steelLight, 0.010f, 0.880f, 0.078f, 0.880f, 0.080f, 0.886f, 0.012f, 0.886f)
        // Remaches.
        val rivets = arrayOf(
            floatArrayOf(-0.086f, 0.888f),
            floatArrayOf(-0.100f, 0.978f),
            floatArrayOf(-0.045f, 0.998f),
            floatArrayOf(0.058f, 0.972f),
            floatArrayOf(0.118f, 0.998f),
            floatArrayOf(0.060f, 0.878f),
        )
        for (rv in rivets) {
            circle(steelLight, rv[0], rv[1], 0.0060f)
            circle(steelHi, rv[0] - 0.0018f, rv[1] - 0.0018f, 0.0024f)
        }
        // Desgaste: arañazos tenues.
        val scratch = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            color = Color.argb(90, 201, 201, 214)
            strokeWidth = max(1.5f, h * 0.0018f)
            strokeCap = Paint.Cap.ROUND
        }
        cv.drawLine(X(-0.040f), Y(0.955f), X(-0.008f), Y(0.972f), scratch)
        cv.drawLine(X(0.058f), Y(1.000f), X(0.096f), Y(1.012f), scratch)
        cv.drawLine(X(-0.112f), Y(0.925f), X(-0.088f), Y(0.936f), scratch)

        // Culata de madera (asoma a la derecha, bajo la mano).
        quad(woodBase, 0.165f, 0.945f, 0.248f, 0.940f, 0.338f, 1.060f, 0.236f, 1.060f)
        quad(woodHi, 0.170f, 0.945f, 0.246f, 0.941f, 0.258f, 0.952f, 0.180f, 0.956f)
        quad(woodDark, 0.236f, 1.040f, 0.330f, 1.040f, 0.338f, 1.060f, 0.236f, 1.060f)

        // Antebrazo derecho con manga y puño.
        quad(sleeve, 0.348f, 1.070f, 0.248f, 1.070f, 0.176f, 0.980f, 0.244f, 0.946f)
        quad(sleeveDark, 0.330f, 1.070f, 0.305f, 1.070f, 0.208f, 0.975f, 0.222f, 0.965f)
        quad(sleeveDark, 0.292f, 1.070f, 0.270f, 1.070f, 0.185f, 0.988f, 0.198f, 0.972f)
        quad(cuff, 0.170f, 0.984f, 0.238f, 0.950f, 0.252f, 0.974f, 0.184f, 1.008f)

        // Mano derecha (guante): dorso, dedos envolviendo la empuñadura y pulgar.
        rrect(gloveDark, 0.149f, 0.901f, 0.239f, 0.994f, 0.024f)
        rrect(glove, 0.153f, 0.905f, 0.235f, 0.990f, 0.022f)
        for (i in 0 until 4) {
            val top = 0.918f + i * 0.0165f
            rrect(gloveDark, 0.116f, top - 0.002f, 0.184f, top + 0.0175f, 0.0085f)
            rrect(glove, 0.118f, top, 0.180f, top + 0.0145f, 0.0070f)
            rrect(gloveHi, 0.124f, top + 0.002f, 0.170f, top + 0.0055f, 0.0018f)
        }
        rrect(gloveDark, 0.146f, 0.884f, 0.219f, 0.913f, 0.013f)
        rrect(glove, 0.150f, 0.888f, 0.215f, 0.909f, 0.0105f)
        rrect(gloveHi, 0.158f, 0.891f, 0.204f, 0.896f, 0.0025f)
        rrect(gloveHi, 0.186f, 0.914f, 0.224f, 0.934f, 0.007f)
        rrect(gloveHi, 0.184f, 0.944f, 0.222f, 0.960f, 0.006f)

        gunBitmap = bmp
        gunH = h
        gunHalfW = halfW
        gunTopY = topY
        return bmp
    }

    /** Pre-renderiza la bomba de madera + mano/antebrazo izquierdos (pieza móvil del bombeo). */
    private fun ensurePump(h: Float): Bitmap {
        pumpBitmap?.let { if (h == pumpH) return it }
        pumpBitmap?.recycle()
        val halfW = ceil(h * PUMP_HALF_W_FRACTION).toInt() + 2
        val topY = h * PUMP_TOP_FRACTION
        val height = ceil(h * PUMP_BOTTOM_FRACTION - topY).toInt() + 2
        val bmp = Bitmap.createBitmap(halfW * 2, height, Bitmap.Config.ARGB_8888)
        val cv = Canvas(bmp)
        val ox = halfW.toFloat()

        fun X(lx: Float): Float = ox + lx * h
        fun Y(ly: Float): Float = ly * h - topY
        fun quad(paint: Paint, x1: Float, y1: Float, x2: Float, y2: Float, x3: Float, y3: Float, x4: Float, y4: Float) {
            val p = Path()
            p.moveTo(X(x1), Y(y1))
            p.lineTo(X(x2), Y(y2))
            p.lineTo(X(x3), Y(y3))
            p.lineTo(X(x4), Y(y4))
            p.close()
            cv.drawPath(p, paint)
        }
        fun rrect(paint: Paint, l: Float, t: Float, r: Float, b: Float, radius: Float) {
            val rect = RectF(X(l), Y(t), X(r), Y(b))
            cv.drawRoundRect(rect, radius * h, radius * h, paint)
        }
        fun fill(color: Int, alpha: Int = 255): Paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            this.color = Color.argb(alpha, Color.red(color), Color.green(color), Color.blue(color))
            style = Paint.Style.FILL
        }

        val woodBase = fill(Color.rgb(138, 79, 38))
        val woodDark = fill(Color.rgb(92, 47, 20))
        val woodHi = fill(Color.rgb(196, 128, 70))
        val woodMid = fill(Color.rgb(168, 100, 50))
        val glove = fill(Color.rgb(40, 36, 48))
        val gloveHi = fill(Color.rgb(92, 86, 108))
        val gloveDark = fill(Color.rgb(18, 16, 24))
        val sleeve = fill(Color.rgb(72, 56, 46))
        val sleeveDark = fill(Color.rgb(44, 32, 26))
        val sleeveHi = fill(Color.rgb(104, 82, 64))
        val cuff = fill(Color.rgb(112, 86, 62))

        // Antebrazo izquierdo (sale por abajo a la izquierda hacia la mano).
        quad(sleeve, -0.365f, 1.075f, -0.255f, 1.075f, -0.105f, 0.865f, -0.172f, 0.805f)
        quad(sleeveDark, -0.345f, 1.075f, -0.326f, 1.075f, -0.165f, 0.840f, -0.178f, 0.822f)
        quad(sleeveDark, -0.300f, 1.075f, -0.282f, 1.075f, -0.150f, 0.862f, -0.162f, 0.846f)
        quad(sleeveHi, -0.360f, 1.050f, -0.348f, 1.050f, -0.168f, 0.815f, -0.176f, 0.824f)
        // Puño de la manga.
        quad(cuff, -0.196f, 0.876f, -0.128f, 0.914f, -0.108f, 0.880f, -0.174f, 0.840f)
        quad(sleeveDark, -0.196f, 0.876f, -0.188f, 0.881f, -0.120f, 0.917f, -0.128f, 0.914f)

        // Bomba de madera (corredera) con perspectiva y estrías.
        quad(woodBase, -0.088f, 0.755f, 0.076f, 0.755f, 0.094f, 0.850f, -0.106f, 0.850f)
        quad(woodHi, -0.088f, 0.755f, 0.076f, 0.755f, 0.079f, 0.767f, -0.092f, 0.767f)
        quad(woodDark, -0.104f, 0.836f, 0.092f, 0.836f, 0.094f, 0.850f, -0.106f, 0.850f)
        quad(woodDark, -0.088f, 0.755f, -0.078f, 0.755f, -0.096f, 0.850f, -0.106f, 0.850f)
        for (i in 0 until 4) {
            val topX = 0.002f + i * 0.019f
            val bottomX = 0.004f + i * 0.021f
            quad(woodDark, topX, 0.768f, topX + 0.006f, 0.768f, bottomX + 0.007f, 0.836f, bottomX, 0.836f)
            quad(woodMid, topX + 0.006f, 0.768f, topX + 0.009f, 0.768f, bottomX + 0.011f, 0.836f, bottomX + 0.007f, 0.836f)
        }

        // Dorso de la mano izquierda.
        rrect(gloveDark, -0.196f, 0.783f, -0.068f, 0.882f, 0.026f)
        rrect(glove, -0.192f, 0.786f, -0.072f, 0.878f, 0.023f)
        rrect(gloveHi, -0.182f, 0.794f, -0.130f, 0.810f, 0.006f)

        // Cuatro dedos envolviendo la bomba por delante.
        for (i in 0 until 4) {
            val left = -0.132f + i * 0.040f
            val top = 0.770f + i * 0.002f
            val bottom = 0.836f + i * 0.0025f
            rrect(gloveDark, left - 0.002f, top - 0.002f, left + 0.038f, bottom + 0.002f, 0.013f)
            rrect(glove, left, top, left + 0.036f, bottom, 0.012f)
            rrect(gloveHi, left + 0.006f, top + 0.004f, left + 0.030f, top + 0.010f, 0.003f)
            rrect(gloveDark, left + 0.004f, bottom - 0.004f, left + 0.032f, bottom, 0.002f)
        }
        // Pulgar sobre la parte derecha de la bomba.
        rrect(gloveDark, 0.028f, 0.780f, 0.088f, 0.808f, 0.013f)
        rrect(glove, 0.031f, 0.783f, 0.085f, 0.805f, 0.011f)
        rrect(gloveHi, 0.038f, 0.786f, 0.076f, 0.791f, 0.0025f)

        pumpBitmap = bmp
        pumpH = h
        pumpHalfW = halfW
        pumpTopY = topY
        return bmp
    }

    // ------------------------------------------------------------ efectos

    private fun drawMuzzleFlash(canvas: Canvas, mx: Float, my: Float, h: Float, flashMs: Int) {
        val pulse = flashScale(flashMs)
        val outer = h * 0.105f * pulse
        val inner = h * 0.038f * pulse
        val cy = my - h * 0.018f
        buildStar(flashPath, mx, cy, outer * 1.30f, outer * 0.92f, 0.34f, 8, 0.0)
        canvas.drawPath(flashPath, flashOuterPaint)
        buildStar(flashInnerPath, mx, cy, outer * 0.74f, outer * 0.58f, 0.40f, 8, PI / 8.0)
        canvas.drawPath(flashInnerPath, flashMidPaint)
        canvas.drawCircle(mx, cy, inner * 1.05f, flashCorePaint)
        canvas.drawCircle(mx - outer * 0.58f, my - h * 0.006f, inner * 0.36f, flashMidPaint)
        canvas.drawCircle(mx + outer * 0.60f, my - h * 0.022f, inner * 0.30f, flashMidPaint)
    }

    private fun buildStar(
        path: Path,
        cx: Float,
        cy: Float,
        outerX: Float,
        outerY: Float,
        innerRatio: Float,
        points: Int,
        rotation: Double,
    ) {
        path.reset()
        val count = points * 2
        for (i in 0 until count) {
            val angle = rotation + PI * i / points - PI / 2.0
            val k = if (i % 2 == 0) 1.0 else innerRatio.toDouble()
            val px = cx + (cos(angle) * outerX * k).toFloat()
            val py = cy + (sin(angle) * outerY * k).toFloat()
            if (i == 0) path.moveTo(px, py) else path.lineTo(px, py)
        }
        path.close()
    }

    private fun drawSmoke(canvas: Canvas, mx: Float, my: Float, h: Float, cooldownMs: Int) {
        if (cooldownMs <= 0 || cooldownMs >= SHOTGUN_COOLDOWN_MS) return
        val age = SHOTGUN_COOLDOWN_MS - cooldownMs
        if (age >= SMOKE_LIFE_MS) return
        val life = age / SMOKE_LIFE_MS.toFloat()
        smokePaint.alpha = ((1f - life) * 125f).toInt().coerceIn(0, 255)
        val baseR = h * (0.014f + 0.030f * life)
        for (i in 0 until 3) {
            val spread = (i - 1) * h * (0.022f + 0.030f * life)
            val rise = -h * (0.012f + (0.060f + i * 0.018f) * life)
            canvas.drawCircle(mx + spread, my + rise, baseR * (0.85f + i * 0.18f), smokePaint)
        }
    }

    private fun drawReticle(
        canvas: Canvas,
        cx: Float,
        cy: Float,
        h: Float,
        hitMs: Int,
        pelletsHit: Int,
    ) {
        val gap = h * 0.013f
        val len = h * 0.016f
        reticleShadowPaint.strokeWidth = max(2f, h * 0.0052f)
        drawTicks(canvas, cx, cy, gap, len, reticleShadowPaint)
        canvas.drawCircle(cx, cy, h * 0.0062f, reticleShadowPaint)
        reticlePaint.strokeWidth = max(2f, h * 0.0030f)
        drawTicks(canvas, cx, cy, gap, len, reticlePaint)
        canvas.drawCircle(cx, cy, h * 0.0042f, reticleDotPaint)

        if (hitMs > 0) {
            val scale = hitMarkerScale(pelletsHit)
            val inner = h * 0.024f * scale
            val outer = inner + h * 0.030f * scale
            hitPaint.strokeWidth = h * 0.008f * scale
            canvas.drawLine(cx - outer, cy - outer, cx - inner, cy - inner, hitPaint)
            canvas.drawLine(cx + inner, cy - inner, cx + outer, cy - outer, hitPaint)
            canvas.drawLine(cx - outer, cy + outer, cx - inner, cy + inner, hitPaint)
            canvas.drawLine(cx + inner, cy + inner, cx + outer, cy + outer, hitPaint)
        }
    }

    private fun drawTicks(canvas: Canvas, cx: Float, cy: Float, gap: Float, len: Float, paint: Paint) {
        canvas.drawLine(cx, cy - gap, cx, cy - gap - len, paint)
        canvas.drawLine(cx, cy + gap, cx, cy + gap + len, paint)
        canvas.drawLine(cx - gap, cy, cx - gap - len, cy, paint)
        canvas.drawLine(cx + gap, cy, cx + gap + len, cy, paint)
    }

    /** Libera los Bitmaps cacheados (tras detener el hilo de render). */
    fun release() {
        gunBitmap?.recycle()
        gunBitmap = null
        gunH = -1f
        pumpBitmap?.recycle()
        pumpBitmap = null
        pumpH = -1f
    }

    companion object {
        /** Debe coincidir con `SHOT_RECOIL_MS` de `core/src/config.rs`. */
        const val SHOT_RECOIL_MS = 120f

        /** Debe coincidir con `SHOT_FLASH_MS` de `core/src/config.rs`. */
        const val SHOT_FLASH_MS = 70f

        /** Debe coincidir con `SHOTGUN_COOLDOWN_MS` de `core/src/config.rs`. */
        const val SHOTGUN_COOLDOWN_MS = 300

        /** Debe coincidir con `HURT_FLASH_MS` de `core/src/config.rs`. */
        const val HURT_FLASH_MS = 130f

        /** ETA (ms) por debajo de la cual el muro tiñe los bordes (espejo de `HudRenderer`). */
        const val WALL_TINT_ETA_MS = 1500

        /** Alpha máximo del tinte rojo por muro cercano. */
        private const val WALL_TINT_MAX_ALPHA = 90

        private const val SMOKE_LIFE_MS = 260

        // Geometría del viewmodel en fracciones de la altura de pantalla.
        private const val GUN_ANCHOR_OFFSET = 0.07f
        private const val MUZZLE_LOCAL_X = -0.060f
        private const val MUZZLE_LOCAL_Y = 0.660f
        private const val GUN_TOP_FRACTION = 0.58f
        private const val GUN_HALF_W_FRACTION = 0.36f
        private const val PUMP_TOP_FRACTION = 0.72f
        private const val PUMP_HALF_W_FRACTION = 0.36f
        private const val PUMP_BOTTOM_FRACTION = 1.07f

        // Fases del bombeo dentro de los 300 ms de cooldown (70 + 100 + 120 = 290 ms).
        private const val PUMP_START_MS = 70f
        private const val PUMP_DOWN_MS = 100f
        private const val PUMP_UP_MS = 120f
        private const val PUMP_TRAVEL_FRACTION = 0.085f

        /** Desplazamiento vertical (px) del arma según el retroceso restante. */
        fun recoilOffsetPx(recoilMs: Int, heightPx: Float): Float {
            val frac = (recoilMs / SHOT_RECOIL_MS).coerceIn(0f, 1f)
            return frac * heightPx * 0.075f
        }

        /**
         * Desplazamiento vertical (px) de la bomba/forend durante el cooldown:
         * 0 al disparar, baja hasta el máximo a los 170 ms y vuelve a subir
         * antes de terminar los 300 ms de cooldown.
         */
        fun pumpOffsetPx(cooldownMs: Int, heightPx: Float): Float {
            val c = cooldownMs.coerceIn(0, SHOTGUN_COOLDOWN_MS)
            if (c <= 0) return 0f
            val age = SHOTGUN_COOLDOWN_MS - c
            val t = when {
                age <= PUMP_START_MS -> 0f
                age <= PUMP_START_MS + PUMP_DOWN_MS ->
                    (age - PUMP_START_MS) / PUMP_DOWN_MS
                age <= PUMP_START_MS + PUMP_DOWN_MS + PUMP_UP_MS ->
                    1f - (age - PUMP_START_MS - PUMP_DOWN_MS) / PUMP_UP_MS
                else -> 0f
            }
            return t.coerceIn(0f, 1f) * heightPx * PUMP_TRAVEL_FRACTION
        }

        /** Escala del fogonazo según el tiempo restante (de 0,78 a 1,10). */
        fun flashScale(flashMs: Int): Float {
            val t = (flashMs / SHOT_FLASH_MS).coerceIn(0f, 1f)
            return 0.78f + 0.32f * t
        }

        /** Alpha [0..110] del flash rojo de daño en los bordes. */
        fun hurtEdgeAlpha(hurtMs: Int): Int {
            val frac = (hurtMs / HURT_FLASH_MS).coerceIn(0f, 1f)
            return (frac * 110f).toInt()
        }

        /** Alpha [0..90] del tinte rojo de bordes cuando ETA < 1,5 s (0 en el spawn). */
        fun wallDangerAlpha(etaMs: Int): Int {
            if (etaMs >= WALL_TINT_ETA_MS) return 0
            val frac = 1f - etaMs.coerceAtLeast(0) / WALL_TINT_ETA_MS.toFloat()
            return (frac * WALL_TINT_MAX_ALPHA).toInt()
        }

        /**
         * Escala del hit marker según perdigones que impactaron (1..5):
         * 1 → 1.0, 3 → 1.2, 5 → 1.4. Sin impactos se queda en 1.0.
         */
        fun hitMarkerScale(pelletsHit: Int): Float {
            val p = pelletsHit.coerceIn(1, 5)
            return 1f + 0.1f * (p - 1)
        }
    }
}
