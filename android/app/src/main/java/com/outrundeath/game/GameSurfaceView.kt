package com.outrundeath.game

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Typeface
import android.util.Log
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import java.nio.ByteBuffer
import java.util.Locale
import java.util.concurrent.locks.LockSupport
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Superficie de juego con hilo de render dedicado.
 *
 * Loop a 60 fps: Rust actualiza estado y renderiza el framebuffer RGBA 320×180;
 * Kotlin lo copia a un [Bitmap] (sin alocaciones por frame) y lo escala
 * nearest-neighbor en el [Canvas] de la superficie, preservando 16:9.
 *
 * Controles:
 * - Mitad izquierda: joystick flotante (movimiento + strafe).
 * - Mitad derecha: swipe horizontal para girar (radianes directos).
 * - Botón inferior derecho `DASH` con cooldown visible.
 *
 * Con `game_over`, cualquier toque reinicia la partida en el siguiente frame
 * (el reinicio se ejecuta en el hilo de render, dueño del `ByteBuffer` nativo).
 */
class GameSurfaceView(context: Context) : SurfaceView(context), SurfaceHolder.Callback {

    private val bitmap = Bitmap.createBitmap(VIEW_W, VIEW_H, Bitmap.Config.ARGB_8888)

    private val blitPaint = Paint().apply {
        isFilterBitmap = false
        isAntiAlias = false
        isDither = false
    }

    private val dstRect = Rect()

    private val inputState = InputState()
    private val frameInput = FrameInput()
    private val audio = AudioSynth()
    private val haptics = Haptics(context.applicationContext)
    private val stateArray = IntArray(StateIndex.LEN)
    private val eventBuffer = IntArray(MAX_EVENTS_PER_FRAME)
    private val radarBuffer = FloatArray(RADAR_FLOATS)
    private val hud = HudRenderer()
    private val weaponRenderer = WeaponRenderer()
    private val radarRenderer = RadarRenderer()

    private val joyBasePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = Color.argb(130, 255, 255, 255)
    }

    private val joyKnobPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        color = Color.argb(170, 229, 57, 53)
    }

    private val dashReadyPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        color = Color.argb(235, 229, 57, 53)
    }

    private val dashCooldownPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        color = Color.argb(150, 20, 20, 26)
    }

    private val dashRingPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = Color.argb(150, 255, 255, 255)
    }

    private val dashTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.WHITE
    }

    private val dashArcPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        color = Color.rgb(255, 109, 0)
    }

    private val dashArcRect = RectF()

    @Volatile
    private var running = false
    private var renderThread: Thread? = null

    /** Escrito por el hilo de render, leído por el hilo de UI para el reinicio. */
    @Volatile
    private var gameOver = false

    @Volatile
    private var restartRequested = false

    /** Semilla distinta por run (el núcleo sigue siendo determinista por semilla). */
    private var runIndex = 0

    // Punteros táctiles activos: escritos en el hilo de UI, leídos en el hilo de render
    // para dibujar el joystick.
    @Volatile
    private var joyPointerId = MotionEvent.INVALID_POINTER_ID

    @Volatile
    private var joyBaseX = 0f

    @Volatile
    private var joyBaseY = 0f

    @Volatile
    private var joyKnobX = 0f

    @Volatile
    private var joyKnobY = 0f

    private var turnPointerId = MotionEvent.INVALID_POINTER_ID
    private var turnLastX = 0f
    private var dashPointerId = MotionEvent.INVALID_POINTER_ID

    init {
        holder.addCallback(this)
        // RGBA_8888: mismo formato que el Bitmap del framebuffer (blit sin conversión).
        // OPAQUE/RGB_565 fuerza conversión por píxel y dispara el frame time (~25 ms).
        holder.setFormat(PixelFormat.RGBA_8888)
        setFocusable(true)
        keepScreenOn = true
    }

    // ---------------------------------------------------------------- surface

    override fun surfaceCreated(holder: SurfaceHolder) {
        Log.i(TAG, "surfaceCreated; core v${coreVersion()}")
        releaseAllPointers()
        gameOver = false
        restartRequested = false
        running = true
        renderThread = Thread({ renderLoop(holder) }, "OutrunRender").also { it.start() }
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        running = false
        val thread = renderThread
        renderThread = null
        if (thread != null && thread !== Thread.currentThread()) {
            try {
                thread.join(JOIN_TIMEOUT_MS)
            } catch (_: InterruptedException) {
                Thread.currentThread().interrupt()
            }
        }
        radarRenderer.release()
        weaponRenderer.release()
    }

    private fun coreVersion(): String =
        runCatching { GameBridge.nativeVersion() }
            .getOrElse { "unavailable (${it.javaClass.simpleName})" }

    private fun seedForRun(index: Int): Int = SEED + index * 7919

    // ------------------------------------------------------------- render loop

    private fun renderLoop(holder: SurfaceHolder) {
        try {
            GameBridge.nativeInit(seedForRun(runIndex))
            GameBridge.nativeRender()
            var frameBuffer: ByteBuffer = GameBridge.nativeFrameBuffer()
                ?: run {
                    Log.e(TAG, "nativeFrameBuffer() devolvió null")
                    return
                }
            Log.i(TAG, "run started seed=${seedForRun(runIndex)}")
            audio.open()

            val frameNs = 1_000_000_000L / TARGET_FPS
            var lastNs = System.nanoTime()
            var nextFrameNs = lastNs
            var fpsStartNs = lastNs
            var fpsFrames = 0
            var sumFrameMs = 0.0
            var sumRustMs = 0.0
            var sumCopyMs = 0.0
            var sumDrawMs = 0.0
            var sumBlitMs = 0.0
            var sumSceneMs = 0.0
            var sumHudMs = 0.0
            var worstFrameMs = 0f

            while (running) {
                if (restartRequested) {
                    restartRequested = false
                    runIndex++
                    val seed = seedForRun(runIndex)
                    GameBridge.nativeInit(seed)
                    GameBridge.nativeRender()
                    val restartedBuffer = GameBridge.nativeFrameBuffer()
                    if (restartedBuffer == null) {
                        Log.e(TAG, "nativeFrameBuffer() devolvió null tras reinicio")
                        break
                    }
                    frameBuffer = restartedBuffer
                    inputState.reset()
                    gameOver = false
                    Log.i(TAG, "run restarted seed=$seed")
                }

                val now = System.nanoTime()
                val dtMs = ((now - lastNs) / 1_000_000L).toInt().coerceIn(1, MAX_DT_MS)
                lastNs = now

                val t0 = System.nanoTime()
                inputState.consume(frameInput)
                GameBridge.nativeUpdate(
                    frameInput.moveX,
                    frameInput.moveY,
                    frameInput.turn,
                    frameInput.dash,
                    dtMs,
                )
                GameBridge.nativeRender()
                val afterRust = System.nanoTime()
                frameBuffer.rewind()
                bitmap.copyPixelsFromBuffer(frameBuffer)
                GameBridge.nativeState(stateArray)
                val eventCount = GameBridge.nativeDrainEvents(eventBuffer)
                GameBridge.nativeRadar(radarBuffer)
                gameOver = stateArray[StateIndex.GAME_OVER] != 0
                handleEvents(eventCount)
                val afterNative = System.nanoTime()
                val canvas = lockCanvasSafely(holder)
                if (canvas != null) {
                    try {
                        drawFrame(canvas, stateArray)
                    } finally {
                        holder.unlockCanvasAndPost(canvas)
                    }
                }
                val t1 = System.nanoTime()
                val frameMs = (t1 - t0) / 1_000_000f
                fpsFrames++
                sumFrameMs += frameMs
                sumRustMs += (afterRust - t0) / 1_000_000f
                sumCopyMs += (afterNative - afterRust) / 1_000_000f
                sumDrawMs += (t1 - afterNative) / 1_000_000f
                sumBlitMs += nsBlit / 1_000_000f
                sumSceneMs += nsScene / 1_000_000f
                sumHudMs += nsHud / 1_000_000f
                if (frameMs > worstFrameMs) worstFrameMs = frameMs

                if (t1 - fpsStartNs >= 1_000_000_000L) {
                    val seconds = (t1 - fpsStartNs) / 1_000_000_000.0
                    Log.i(
                        TAG,
                        String.format(
                            Locale.US,
                            "fps=%.1f avg=%.2fms (rust=%.2fms copy=%.2fms draw=%.2fms " +
                                "[blit=%.2f scene=%.2f hud=%.2f]) worst=%.2fms " +
                                "| wave=%d combo=%d score=%d hp=%d kills=%d",
                            fpsFrames / seconds,
                            sumFrameMs / fpsFrames,
                            sumRustMs / fpsFrames,
                            sumCopyMs / fpsFrames,
                            sumDrawMs / fpsFrames,
                            sumBlitMs / fpsFrames,
                            sumSceneMs / fpsFrames,
                            sumHudMs / fpsFrames,
                            worstFrameMs,
                            stateArray[StateIndex.WAVE],
                            stateArray[StateIndex.COMBO],
                            stateArray[StateIndex.SCORE],
                            stateArray[StateIndex.HP],
                            stateArray[StateIndex.KILLS],
                        ),
                    )
                    fpsFrames = 0
                    fpsStartNs = t1
                    sumFrameMs = 0.0
                    sumRustMs = 0.0
                    sumCopyMs = 0.0
                    sumDrawMs = 0.0
                    sumBlitMs = 0.0
                    sumSceneMs = 0.0
                    sumHudMs = 0.0
                    worstFrameMs = 0f
                }

                // Pacing: despierta en el siguiente slot de 16,6 ms sin busy-wait.
                nextFrameNs += frameNs
                val sleepNs = nextFrameNs - System.nanoTime()
                if (sleepNs > 0L) {
                    LockSupport.parkNanos(sleepNs)
                } else if (sleepNs < -frameNs * 4) {
                    // Atraso de más de 4 frames (p.ej. app en background): resincronizar.
                    nextFrameNs = System.nanoTime()
                }
            }
        } catch (t: Throwable) {
            Log.e(TAG, "render loop falló", t)
        } finally {
            inputState.reset()
            gameOver = false
            audio.release()
            GameBridge.nativeShutdown()
        }
    }

    /** Traduce los eventos `EV_*` de Rust (Task 12) a SFX sintetizados y vibraciones. */
    private fun handleEvents(count: Int) {
        for (i in 0 until count) {
            when (eventBuffer[i]) {
                EV_SHOT -> {
                    audio.play(SfxGen.SHOT)
                    haptics.pulse(10L)
                }
                EV_HIT -> audio.play(SfxGen.HIT)
                EV_EXPLOSION -> {
                    audio.play(SfxGen.EXPLOSION)
                    haptics.pulse(24L)
                }
                EV_HURT -> {
                    audio.play(SfxGen.HURT)
                    haptics.pulse(30L)
                }
                EV_DASH -> {
                    audio.play(SfxGen.DASH)
                    haptics.pulse(12L)
                }
                EV_PICKUP -> audio.play(SfxGen.PICKUP)
                EV_WAVE -> audio.play(SfxGen.WAVE)
                EV_GAME_OVER -> {
                    audio.play(SfxGen.GAME_OVER)
                    haptics.pulse(60L)
                }
            }
        }
    }

    private fun lockCanvasSafely(holder: SurfaceHolder): Canvas? =
        try {
            // Canvas acelerado por hardware (API 26+, minSdk 26): el blit escalado
            // nearest-neighbor (isFilterBitmap = false → GL_NEAREST) y los textos
            // son mucho más rápidos que en Canvas software.
            holder.lockHardwareCanvas()
        } catch (_: IllegalStateException) {
            null
        } catch (_: IllegalArgumentException) {
            null
        }

    // ------------------------------------------------------------------ dibujo

    // Telemetría de sub-etapas de dibujo (ns); solo la usa el hilo de render.
    private var nsBlit = 0L
    private var nsScene = 0L
    private var nsHud = 0L

    private fun drawFrame(canvas: Canvas, state: IntArray) {
        val cw = canvas.width
        val ch = canvas.height
        if (state[StateIndex.GAME_OVER] == 0) canvas.drawColor(Color.BLACK)
        val tA = System.nanoTime()
        if (state[StateIndex.GAME_OVER] == 0) {
            // Aspect-fit 16:9 con píxeles nítidos (sin filtrado).
            val scale = min(cw / VIEW_W.toFloat(), ch / VIEW_H.toFloat())
            val dw = VIEW_W * scale
            val dh = VIEW_H * scale
            val left = (cw - dw) * 0.5f
            val top = (ch - dh) * 0.5f
            dstRect.set(
                left.roundToInt(),
                top.roundToInt(),
                (left + dw).roundToInt(),
                (top + dh).roundToInt(),
            )
            canvas.drawBitmap(bitmap, null, dstRect, blitPaint)
            val tB = System.nanoTime()
            drawTouchControls(
                canvas,
                cw.toFloat(),
                ch.toFloat(),
                state[StateIndex.DASH_COOLDOWN_MS],
            )
            weaponRenderer.draw(canvas, state)
            radarRenderer.draw(
                canvas,
                radarBuffer,
                cw * RADAR_CX_FRACTION,
                ch * RADAR_CY_FRACTION,
                ch * RADAR_RADIUS_FRACTION,
                ch.toFloat(),
            )
            val tC = System.nanoTime()
            hud.draw(canvas, state)
            val tD = System.nanoTime()
            nsBlit = tB - tA
            nsScene = tC - tB
            nsHud = tD - tC
        } else {
            hud.draw(canvas, state)
            nsBlit = 0L
            nsScene = 0L
            nsHud = System.nanoTime() - tA
        }
    }

    private fun drawTouchControls(canvas: Canvas, cw: Float, ch: Float, dashCooldownMs: Int) {
        // Joystick flotante: solo visible mientras se usa.
        if (joyPointerId != MotionEvent.INVALID_POINTER_ID) {
            val radius = ch * JOY_RADIUS_FRACTION
            joyBasePaint.strokeWidth = ch * 0.008f
            canvas.drawCircle(joyBaseX, joyBaseY, radius, joyBasePaint)
            canvas.drawCircle(
                joyBaseX + joyKnobX,
                joyBaseY + joyKnobY,
                radius * 0.42f,
                joyKnobPaint,
            )
        }

        // Botón DASH con cooldown.
        val radius = ch * DASH_RADIUS_FRACTION
        val cx = cw - ch * DASH_MARGIN_X_FRACTION
        val cy = ch - ch * DASH_MARGIN_Y_FRACTION
        val onCooldown = dashCooldownMs > 0
        canvas.drawCircle(cx, cy, radius, if (onCooldown) dashCooldownPaint else dashReadyPaint)
        dashRingPaint.strokeWidth = ch * 0.006f
        canvas.drawCircle(cx, cy, radius, dashRingPaint)

        if (onCooldown) {
            val readyFraction = 1f - (dashCooldownMs / DASH_COOLDOWN_MS).coerceIn(0f, 1f)
            val inset = radius * 0.10f
            dashArcRect.set(
                cx - radius + inset,
                cy - radius + inset,
                cx + radius - inset,
                cy + radius - inset,
            )
            dashArcPaint.strokeWidth = radius * 0.12f
            canvas.drawArc(dashArcRect, -90f, 360f * readyFraction, false, dashArcPaint)
        }

        dashTextPaint.textSize = radius * 0.40f
        dashTextPaint.color = if (onCooldown) Color.argb(150, 255, 255, 255) else Color.WHITE
        val baseline = cy - (dashTextPaint.ascent() + dashTextPaint.descent()) * 0.5f
        canvas.drawText("DASH", cx, baseline, dashTextPaint)
    }

    // ---------------------------------------------------------------- controles

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (gameOver) {
            // Con la partida terminada, cualquier toque reinicia (en el hilo de render).
            if (event.actionMasked == MotionEvent.ACTION_DOWN) {
                restartRequested = true
                performClick()
            }
            return true
        }
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val index = event.actionIndex
                onPointerDown(event.getPointerId(index), event.getX(index), event.getY(index))
            }
            MotionEvent.ACTION_MOVE -> {
                for (i in 0 until event.pointerCount) {
                    onPointerMove(event.getPointerId(i), event.getX(i), event.getY(i))
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val index = event.actionIndex
                onPointerUp(event.getPointerId(index))
                if (event.actionMasked == MotionEvent.ACTION_UP) performClick()
            }
            MotionEvent.ACTION_CANCEL -> {
                releaseAllPointers()
                performClick()
            }
        }
        return true
    }

    override fun performClick(): Boolean {
        super.performClick()
        return true
    }

    private fun onPointerDown(id: Int, x: Float, y: Float) {
        val w = width.toFloat()
        val h = height.toFloat()
        when {
            x < w * 0.5f && joyPointerId == MotionEvent.INVALID_POINTER_ID -> {
                joyPointerId = id
                joyBaseX = x
                joyBaseY = y
                joyKnobX = 0f
                joyKnobY = 0f
                inputState.setMove(0f, 0f)
            }
            InputMapper.isInsideCircle(
                x,
                y,
                w - h * DASH_MARGIN_X_FRACTION,
                h - h * DASH_MARGIN_Y_FRACTION,
                h * DASH_RADIUS_FRACTION,
            ) -> {
                dashPointerId = id
                inputState.requestDash()
            }
            turnPointerId == MotionEvent.INVALID_POINTER_ID -> {
                turnPointerId = id
                turnLastX = x
            }
        }
    }

    private fun onPointerMove(id: Int, x: Float, y: Float) {
        if (id == joyPointerId) {
            val v = InputMapper.joystick(
                x - joyBaseX,
                y - joyBaseY,
                height * JOY_RADIUS_FRACTION,
            )
            inputState.setMove(v.moveX, v.moveY)
            joyKnobX = v.knobX
            joyKnobY = v.knobY
        } else if (id == turnPointerId) {
            val dx = x - turnLastX
            turnLastX = x
            if (dx != 0f) inputState.addTurn(InputMapper.turnRadians(dx))
        }
    }

    private fun onPointerUp(id: Int) {
        when (id) {
            joyPointerId -> {
                joyPointerId = MotionEvent.INVALID_POINTER_ID
                joyKnobX = 0f
                joyKnobY = 0f
                inputState.setMove(0f, 0f)
            }
            turnPointerId -> turnPointerId = MotionEvent.INVALID_POINTER_ID
            dashPointerId -> dashPointerId = MotionEvent.INVALID_POINTER_ID
        }
    }

    private fun releaseAllPointers() {
        joyPointerId = MotionEvent.INVALID_POINTER_ID
        turnPointerId = MotionEvent.INVALID_POINTER_ID
        dashPointerId = MotionEvent.INVALID_POINTER_ID
        joyKnobX = 0f
        joyKnobY = 0f
        inputState.reset()
    }

    companion object {
        const val VIEW_W = 320
        const val VIEW_H = 180

        private const val TARGET_FPS = 60
        private const val MAX_DT_MS = 50
        private const val MAX_EVENTS_PER_FRAME = 32
        private const val RADAR_FLOATS = 100

        // Radar circular: abajo, a la izquierda del arma (no tapa la escopeta).
        private const val RADAR_CX_FRACTION = 0.29f
        private const val RADAR_CY_FRACTION = 0.80f
        private const val RADAR_RADIUS_FRACTION = 0.125f
        private const val JOIN_TIMEOUT_MS = 2_000L
        private const val SEED = 0xD3A7
        private const val TAG = "OutrunDeath"

        /** Debe coincidir con `DASH_COOLDOWN_MS` de `core/src/config.rs`. */
        private const val DASH_COOLDOWN_MS = 900f

        // Códigos de evento: deben coincidir con `EV_*` de `core/src/config.rs`.
        private const val EV_SHOT = 1
        private const val EV_HIT = 2
        private const val EV_EXPLOSION = 3
        private const val EV_HURT = 4
        private const val EV_DASH = 5
        private const val EV_PICKUP = 6
        private const val EV_GAME_OVER = 7
        private const val EV_WAVE = 8

        private const val JOY_RADIUS_FRACTION = 0.14f
        private const val DASH_RADIUS_FRACTION = 0.11f
        private const val DASH_MARGIN_X_FRACTION = 0.22f
        private const val DASH_MARGIN_Y_FRACTION = 0.24f
    }
}
