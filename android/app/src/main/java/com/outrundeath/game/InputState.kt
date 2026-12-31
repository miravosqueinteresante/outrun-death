package com.outrundeath.game

/** Snapshot reutilizable de la entrada consumida por el hilo de render (sin alocaciones por frame). */
class FrameInput {
    var moveX: Float = 0f
    var moveY: Float = 0f
    var turn: Float = 0f
    var fire: Boolean = false
}

/**
 * Estado de entrada compartido entre el hilo de UI (touch) y el hilo de render.
 *
 * `moveX`/`moveY` y `fire` persisten mientras el joystick o el botón FIRE estén
 * pulsados (sin auto-fire: al soltar FIRE deja de disparar); `turn` es efímero y
 * se consume una sola vez por frame.
 */
class InputState {
    private val lock = Any()
    private var moveX = 0f
    private var moveY = 0f
    private var turnAccum = 0f
    private var firing = false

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

    /** Mantiene el disparo mientras el dedo siga sobre el botón FIRE. */
    fun setFiring(firing: Boolean) {
        synchronized(lock) {
            this.firing = firing
        }
    }

    fun reset() {
        synchronized(lock) {
            moveX = 0f
            moveY = 0f
            turnAccum = 0f
            firing = false
        }
    }

    /** Copia la entrada a `out` y resetea lo efímero (solo `turn`). */
    fun consume(out: FrameInput) {
        synchronized(lock) {
            out.moveX = moveX
            out.moveY = moveY
            out.turn = turnAccum
            out.fire = firing
            turnAccum = 0f
        }
    }
}
