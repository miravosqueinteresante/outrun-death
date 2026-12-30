package com.outrundeath.game

/** Snapshot reutilizable de la entrada consumida por el hilo de render (sin alocaciones por frame). */
class FrameInput {
    var moveX: Float = 0f
    var moveY: Float = 0f
    var turn: Float = 0f
    var dash: Boolean = false
}

/**
 * Estado de entrada compartido entre el hilo de UI (touch) y el hilo de render.
 *
 * `moveX`/`moveY` persisten mientras el joystick esté activo; `turn` y `dash`
 * son efímeros y se consumen una sola vez por frame.
 */
class InputState {
    private val lock = Any()
    private var moveX = 0f
    private var moveY = 0f
    private var turnAccum = 0f
    private var dashQueued = false

    fun setMove(x: Float, y: Float) {
        synchronized(lock) {
            moveX = x
            moveY = y
        }
    }

    fun addTurn(radians: Float) {
        synchronized(lock) {
            turnAccum += radians
        }
    }

    fun requestDash() {
        synchronized(lock) {
            dashQueued = true
        }
    }

    fun reset() {
        synchronized(lock) {
            moveX = 0f
            moveY = 0f
            turnAccum = 0f
            dashQueued = false
        }
    }

    /** Copia la entrada a `out` y resetea lo efímero (turn/dash). */
    fun consume(out: FrameInput) {
        synchronized(lock) {
            out.moveX = moveX
            out.moveY = moveY
            out.turn = turnAccum
            out.dash = dashQueued
            turnAccum = 0f
            dashQueued = false
        }
    }
}
