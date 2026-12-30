package com.outrundeath.game

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Rect
import android.util.Log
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
 * Kotlin lo copia a un [Bitmap] (mismo buffer, sin alocaciones por frame) y lo
 * escala nearest-neighbor en el [Canvas] de la superficie, preservando 16:9.
 */
class GameSurfaceView(context: Context) : SurfaceView(context), SurfaceHolder.Callback {

    private val bitmap = Bitmap.createBitmap(VIEW_W, VIEW_H, Bitmap.Config.ARGB_8888)

    private val blitPaint = Paint().apply {
        isFilterBitmap = false
        isAntiAlias = false
        isDither = false
    }

    private val dstRect = Rect()

    @Volatile
    private var running = false
    private var renderThread: Thread? = null

    init {
        holder.addCallback(this)
        holder.setFormat(PixelFormat.RGBA_8888)
        setFocusable(true)
        keepScreenOn = true
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        Log.i(TAG, "surfaceCreated; core v${coreVersion()}")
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
    }

    private fun coreVersion(): String =
        runCatching { GameBridge.nativeVersion() }
            .getOrElse { "unavailable (${it.javaClass.simpleName})" }

    private fun renderLoop(holder: SurfaceHolder) {
        try {
            GameBridge.nativeInit(SEED)
            GameBridge.nativeRender()
            val frameBuffer: ByteBuffer = GameBridge.nativeFrameBuffer()
                ?: run {
                    Log.e(TAG, "nativeFrameBuffer() devolvió null")
                    return
                }

            val frameNs = 1_000_000_000L / TARGET_FPS
            var lastNs = System.nanoTime()
            var nextFrameNs = lastNs
            var fpsStartNs = lastNs
            var fpsFrames = 0
            var sumFrameMs = 0.0
            var worstFrameMs = 0f

            while (running) {
                val now = System.nanoTime()
                val dtMs = ((now - lastNs) / 1_000_000L).toInt().coerceIn(1, MAX_DT_MS)
                lastNs = now

                val t0 = System.nanoTime()
                // Sin controles todavía (Task 9): solo render del estado inicial.
                GameBridge.nativeUpdate(0f, 0f, 0f, false, dtMs)
                GameBridge.nativeRender()
                frameBuffer.rewind()
                bitmap.copyPixelsFromBuffer(frameBuffer)

                val canvas = lockCanvasSafely(holder)
                if (canvas != null) {
                    try {
                        drawFrame(canvas)
                    } finally {
                        holder.unlockCanvasAndPost(canvas)
                    }
                }
                val t1 = System.nanoTime()
                val frameMs = (t1 - t0) / 1_000_000f
                fpsFrames++
                sumFrameMs += frameMs
                if (frameMs > worstFrameMs) worstFrameMs = frameMs

                if (t1 - fpsStartNs >= 1_000_000_000L) {
                    val seconds = (t1 - fpsStartNs) / 1_000_000_000.0
                    Log.i(
                        TAG,
                        String.format(
                            Locale.US,
                            "fps=%.1f avg=%.2fms worst=%.2fms",
                            fpsFrames / seconds,
                            sumFrameMs / fpsFrames,
                            worstFrameMs,
                        ),
                    )
                    fpsFrames = 0
                    fpsStartNs = t1
                    sumFrameMs = 0.0
                    worstFrameMs = 0f
                }

                // Pacing: despierta en el siguiente slot de 16,6 ms sin busy-wait.
                nextFrameNs += frameNs
                val sleepNs = nextFrameNs - System.nanoTime()
                if (sleepNs > 0L) {
                    LockSupport.parkNanos(sleepNs)
                } else if (sleepNs < -frameNs * 4) {
                    // Nos atrasamos más de 4 frames (p.ej. app en background): resincronizar.
                    nextFrameNs = System.nanoTime()
                }
            }
        } catch (t: Throwable) {
            Log.e(TAG, "render loop falló", t)
        } finally {
            GameBridge.nativeShutdown()
        }
    }

    private fun lockCanvasSafely(holder: SurfaceHolder): Canvas? =
        try {
            holder.lockCanvas()
        } catch (_: IllegalStateException) {
            null
        } catch (_: IllegalArgumentException) {
            null
        }

    private fun drawFrame(canvas: Canvas) {
        val cw = canvas.width
        val ch = canvas.height
        canvas.drawColor(Color.BLACK)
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
    }

    companion object {
        const val VIEW_W = 320
        const val VIEW_H = 180

        private const val TARGET_FPS = 60
        private const val MAX_DT_MS = 50
        private const val JOIN_TIMEOUT_MS = 2_000L
        private const val SEED = 0xD3A7
        private const val TAG = "OutrunDeath"
    }
}
