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
 * Controles v0.3:
 * - Mitad izquierda: joystick flotante (movimiento + strafe) con deadzone radial 0,15.
 * - Botón inferior derecho `FIRE`: mantener pulsado dispara en automático cada 300 ms;
 *   soltar deja de disparar (sin auto-fire), con buffer de 120 ms si se suelta cerca de
 *   estar listo. Arrastrar ese mismo dedo mientras se mantiene FIRE gira la cámara
 *   (fire-and-drag); un swipe en la mitad derecha o un tercer dedo también giran.
 * - Pulso sonoro/háptico `WALL_WARN` (evento 9) como máximo cada 500 ms si ETA < 1,5 s.
 * - Al terminar la run (extracción o derrota), cualquier toque reinicia en el
 *   siguiente frame con semilla nueva (el reinicio se ejecuta en el hilo de render,
 *   dueño del `ByteBuffer` nativo).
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
    private val feedback = FeedbackDispatcher(context)
    private val scoreStore = ScoreStore(context)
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

    private val fireReadyPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        color = Color.argb(232, 198, 48, 36)
    }

    private val fireActivePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        color = Color.argb(250, 255, 122, 32)
    }

    private val fireCooldownPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        color = Color.argb(205, 96, 34, 28)
    }

    private val fireRingPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = Color.argb(170, 255, 255, 255)
    }

    private val fireTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        color = Color.WHITE
    }

    private val fireArcPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        color = Color.rgb(255, 176, 32)
    }

    private val fireArcRect = RectF()

    @Volatile
    private var running = false
    private var renderThread: Thread? = null

    /** Escrito por el hilo de render, leído por el hilo de UI para el reinicio. */
    @Volatile
    private var runEnded = false

    @Volatile
    private var restartRequested = false

    /** Semilla distinta por run (el núcleo sigue siendo determinista por semilla). */
    private var runIndex = 0

    // Récord local y estado de fin de run (solo hilo de render).
    private var bestScore = scoreStore.loadBest()
    private var newBest = false
    private var runSubmitted = false

    // Punteros táctiles activos: escritos en el hilo de UI, leídos en el hilo de render
    // para dibujar el joystick y el estado del botón FIRE.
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
    private var firePointerId = MotionEvent.INVALID_POINTER_ID
    private var fireLastX = 0f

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
        runEnded = false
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
            // Prioridad de render: reduce jitter frente a hilos de fondo del sistema.
            android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_DISPLAY)
            GameBridge.nativeInit(seedForRun(runIndex))
            GameBridge.nativeRender()
            var frameBuffer: ByteBuffer = GameBridge.nativeFrameBuffer()
                ?: run {
                    Log.e(TAG, "nativeFrameBuffer() devolvió null")
                    return
                }
            runSubmitted = false
            newBest = false
            Log.i(TAG, "run started seed=${seedForRun(runIndex)}")
            feedback.start()

            val frameNs = 1_000_000_000L / TARGET_FPS
            var lastNs = System.nanoTime()
            var nextFrameNs = lastNs
            var fpsStartNs = lastNs
            var fpsFrames = 0
            var sumFrameMs = 0.0
            var sumRustMs = 0.0
            var sumCopyMs = 0.0
            var sumDrawMs = 0.0
            var worstFrameMs = 0f
            var lastWallWarnNs = 0L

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
                    runEnded = false
                    runSubmitted = false
                    newBest = false
                    lastWallWarnNs = 0L
                    Log.i(TAG, "run restarted seed=$seed")
                }

                val now = System.nanoTime()
                val dtMs = ((now - lastNs) / 1_000_000L).toInt().coerceIn(1, MAX_DT_MS)
                lastNs = now

                val t0 = System.nanoTime()
                // El cooldown del snapshot anterior alimenta el buffer de FIRE.
                inputState.consume(frameInput, stateArray[StateIndex.FIRE_COOLDOWN_MS])
                GameBridge.nativeUpdate(
                    frameInput.moveX,
                    frameInput.moveY,
                    frameInput.turn,
                    frameInput.fire,
                    dtMs,
                )
                GameBridge.nativeRender()
                val afterRust = System.nanoTime()
                frameBuffer.rewind()
                bitmap.copyPixelsFromBuffer(frameBuffer)
                GameBridge.nativeState(stateArray)
                val eventCount = GameBridge.nativeDrainEvents(eventBuffer)
                GameBridge.nativeRadar(radarBuffer)
                val ended = stateArray[StateIndex.GAME_OVER] != 0 ||
                    stateArray[StateIndex.EXTRACTED] != 0
                runEnded = ended
                if (ended && !runSubmitted) {
                    runSubmitted = true
                    val score = stateArray[StateIndex.SCORE]
                    newBest = scoreStore.submit(score)
                    if (score > bestScore) bestScore = score
                }
                for (i in 0 until eventCount) feedback.post(eventBuffer[i])
                // Pulso de proximidad del muro: como máximo uno cada 500 ms con ETA < 1,5 s.
                if (!ended &&
                    stateArray[StateIndex.WALL_ETA_MS] < HudRenderer.WALL_CRITICAL_ETA_MS &&
                    now - lastWallWarnNs >= WALL_WARN_INTERVAL_NS
                ) {
                    lastWallWarnNs = now
                    feedback.post(GameEvents.WALL_WARN)
                }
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
                if (frameMs > worstFrameMs) worstFrameMs = frameMs

                if (t1 - fpsStartNs >= 1_000_000_000L) {
                    val seconds = (t1 - fpsStartNs) / 1_000_000_000.0
                    Log.i(
                        TAG,
                        String.format(
                            Locale.US,
                            "fps=%.1f avg=%.2fms (rust=%.2fms copy=%.2fms draw=%.2fms) worst=%.2fms " +
                                "| sector=%d score=%d hp=%d kills=%d wall=%.1f eta=%.1fs t=%.1fs",
                            fpsFrames / seconds,
                            sumFrameMs / fpsFrames,
                            sumRustMs / fpsFrames,
                            sumCopyMs / fpsFrames,
                            sumDrawMs / fpsFrames,
                            worstFrameMs,
                            stateArray[StateIndex.SECTOR],
                            stateArray[StateIndex.SCORE],
                            stateArray[StateIndex.HP],
                            stateArray[StateIndex.KILLS],
                            stateArray[StateIndex.WALL_DIST_X100] / 100f,
                            stateArray[StateIndex.WALL_ETA_MS] / 1000f,
                            stateArray[StateIndex.ELAPSED_DS] / 10f,
                        ),
                    )
                    fpsFrames = 0
                    fpsStartNs = t1
                    sumFrameMs = 0.0
                    sumRustMs = 0.0
                    sumCopyMs = 0.0
                    sumDrawMs = 0.0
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
            runEnded = false
            feedback.stop()
            GameBridge.nativeShutdown()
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

    private fun drawFrame(canvas: Canvas, state: IntArray) {
        val cw = canvas.width
        val ch = canvas.height
        val ended = state[StateIndex.GAME_OVER] != 0 || state[StateIndex.EXTRACTED] != 0
        if (ended) {
            // El overlay opaco de fin de run cubre toda la pantalla: no hace falta limpiar.
            hud.draw(canvas, state, bestScore, newBest)
            return
        }
        canvas.drawColor(Color.BLACK)
        run {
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
            drawTouchControls(
                canvas,
                cw.toFloat(),
                ch.toFloat(),
                state[StateIndex.FIRE_COOLDOWN_MS],
                firePointerId != MotionEvent.INVALID_POINTER_ID,
            )
            weaponRenderer.draw(canvas, state)
            radarRenderer.draw(
                canvas,
                radarBuffer,
                cw * RADAR_CX_FRACTION,
                ch * RADAR_CY_FRACTION,
                ch * RADAR_RADIUS_FRACTION,
                ch.toFloat(),
                state[StateIndex.WALL_DIST_X100],
            )
        }
        hud.draw(canvas, state, bestScore, newBest)
    }

    private fun drawTouchControls(
        canvas: Canvas,
        cw: Float,
        ch: Float,
        fireCooldownMs: Int,
        firing: Boolean,
    ) {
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

        // Botón FIRE con anillo de bombeo durante el cooldown.
        val radius = ch * FIRE_RADIUS_FRACTION
        val cx = cw - ch * FIRE_MARGIN_X_FRACTION
        val cy = ch - ch * FIRE_MARGIN_Y_FRACTION
        val onCooldown = fireCooldownMs > 0
        val fill = when {
            firing -> fireActivePaint
            onCooldown -> fireCooldownPaint
            else -> fireReadyPaint
        }
        canvas.drawCircle(cx, cy, radius, fill)
        fireRingPaint.strokeWidth = ch * 0.007f
        canvas.drawCircle(cx, cy, radius, fireRingPaint)

        if (onCooldown) {
            val readyFraction = 1f - (fireCooldownMs / FIRE_COOLDOWN_MS).coerceIn(0f, 1f)
            val inset = radius * 0.10f
            fireArcRect.set(
                cx - radius + inset,
                cy - radius + inset,
                cx + radius - inset,
                cy + radius - inset,
            )
            fireArcPaint.strokeWidth = radius * 0.13f
            canvas.drawArc(fireArcRect, -90f, 360f * readyFraction, false, fireArcPaint)
        }

        fireTextPaint.textSize = radius * 0.38f
        fireTextPaint.color = if (onCooldown && !firing) {
            Color.argb(170, 255, 255, 255)
        } else {
            Color.WHITE
        }
        val baseline = cy - (fireTextPaint.ascent() + fireTextPaint.descent()) * 0.5f
        canvas.drawText("FIRE", cx, baseline, fireTextPaint)
    }

    // ---------------------------------------------------------------- controles

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (runEnded) {
            // Con la run terminada (extracción o derrota), cualquier toque reinicia
            // en el hilo de render.
            if (event.actionMasked == MotionEvent.ACTION_DOWN) {
                releaseAllPointers()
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
            firePointerId == MotionEvent.INVALID_POINTER_ID && InputMapper.isInsideCircle(
                x,
                y,
                w - h * FIRE_MARGIN_X_FRACTION,
                h - h * FIRE_MARGIN_Y_FRACTION,
                h * FIRE_RADIUS_FRACTION,
            ) -> {
                // Pulsar FIRE dispara mientras se mantenga; arrastrar este mismo dedo gira.
                firePointerId = id
                fireLastX = x
                inputState.setFiring(true)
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
        } else if (id == firePointerId) {
            // Fire-and-drag: el dedo que mantiene FIRE también apunta al arrastrar.
            val dx = x - fireLastX
            fireLastX = x
            if (dx != 0f) inputState.addTurn(InputMapper.fireDragTurn(dx))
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
            firePointerId -> {
                firePointerId = MotionEvent.INVALID_POINTER_ID
                inputState.setFiring(false)
            }
            turnPointerId -> turnPointerId = MotionEvent.INVALID_POINTER_ID
        }
    }

    private fun releaseAllPointers() {
        joyPointerId = MotionEvent.INVALID_POINTER_ID
        turnPointerId = MotionEvent.INVALID_POINTER_ID
        firePointerId = MotionEvent.INVALID_POINTER_ID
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

        /** Intervalo mínimo (ns) entre pulsos de proximidad del muro. */
        private const val WALL_WARN_INTERVAL_NS = 500_000_000L

        /** Debe coincidir con `SHOTGUN_COOLDOWN_MS` de `core/src/config.rs`. */
        private const val FIRE_COOLDOWN_MS = 300f

        private const val JOY_RADIUS_FRACTION = 0.14f
        private const val FIRE_RADIUS_FRACTION = 0.11f
        private const val FIRE_MARGIN_X_FRACTION = 0.22f
        private const val FIRE_MARGIN_Y_FRACTION = 0.24f
    }
}
