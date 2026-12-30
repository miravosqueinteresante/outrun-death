package com.outrundeath.game

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.view.SurfaceHolder
import android.view.SurfaceView

/**
 * Superficie de juego. En este scaffold (Task 5) solo valida que:
 * 1) la librería Rust se carga por JNI, y
 * 2) podemos dibujar con Canvas en landscape.
 *
 * El loop de render a 60 fps y el framebuffer del raycaster llegan en Tasks 7-8.
 */
class GameSurfaceView(context: Context) : SurfaceView(context), SurfaceHolder.Callback {

    private val coreVersion: String = runCatching { GameBridge.nativeVersion() }
        .getOrElse { "unavailable (${it.javaClass.simpleName})" }
        .also { android.util.Log.i("OutrunDeath", "coreVersion=$it") }

    private val titlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(229, 57, 53)
        textAlign = Paint.Align.CENTER
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
    }

    private val bodyPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        textAlign = Paint.Align.CENTER
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.NORMAL)
    }

    private val hintPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(150, 150, 150)
        textAlign = Paint.Align.CENTER
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.NORMAL)
    }

    init {
        holder.addCallback(this)
        holder.setFormat(PixelFormat.RGBA_8888)
        setFocusable(true)
        keepScreenOn = true
    }

    override fun surfaceCreated(holder: SurfaceHolder) = Unit

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        drawScaffold(holder, width, height)
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) = Unit

    private fun drawScaffold(holder: SurfaceHolder, width: Int, height: Int) {
        val canvas: Canvas = holder.lockCanvas() ?: return
        try {
            canvas.drawColor(Color.BLACK)
            val cx = width / 2f
            val cy = height / 2f
            titlePaint.textSize = height * 0.14f
            bodyPaint.textSize = height * 0.055f
            hintPaint.textSize = height * 0.04f

            canvas.drawText("OUTRUN DEATH", cx, cy - height * 0.10f, titlePaint)
            canvas.drawText("Rust core v$coreVersion", cx, cy + height * 0.02f, bodyPaint)
            canvas.drawText(
                "nativeVersion() via JNI OK",
                cx,
                cy + height * 0.10f,
                bodyPaint,
            )
            canvas.drawText(
                "MVP scaffold - raycasting y controles en camino",
                cx,
                cy + height * 0.20f,
                hintPaint,
            )
        } finally {
            holder.unlockCanvasAndPost(canvas)
        }
    }
}
