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
 *
 * Buffer de FIRE (v0.3): si el jugador suelta el botón (o hace un toque rápido
 * entre frames) con un cooldown restante ≤ [FIRE_BUFFER_MS], el disparo queda
 * pendiente y se emite una sola vez cuando el cooldown llega a 0. Con cooldown
 * mayor el toque se descarta.
 */
class InputState {
    private val lock = Any()
    private var moveX = 0f
    private var moveY = 0f
    private var turnAccum = 0f
    private var firing = false
    private var pressPending = false
    private var wasFiring = false
    private var bufferedFire = false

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
            if (firing && !this.firing) pressPending = true
            this.firing = firing
        }
    }

    fun reset() {
        synchronized(lock) {
            moveX = 0f
            moveY = 0f
            turnAccum = 0f
            firing = false
            pressPending = false
            wasFiring = false
            bufferedFire = false
        }
    }

    /**
     * Copia la entrada a `out` y resetea lo efímero (solo `turn`).
     * `cooldownMs` es el cooldown de disparo restante del snapshot anterior;
     * se usa para el buffer de FIRE de [FIRE_BUFFER_MS].
     */
    fun consume(out: FrameInput, cooldownMs: Int = 0) {
        synchronized(lock) {
            out.moveX = moveX
            out.moveY = moveY
            out.turn = turnAccum
            turnAccum = 0f
            if (firing) {
                out.fire = true
                pressPending = false
                wasFiring = true
                bufferedFire = false
            } else {
                val released = wasFiring
                wasFiring = false
                if ((released || pressPending) && cooldownMs in 0..FIRE_BUFFER_MS) {
                    bufferedFire = true
                }
                pressPending = false
                if (bufferedFire && cooldownMs <= 0) {
                    out.fire = true
                    bufferedFire = false
                } else {
                    out.fire = false
                    if (bufferedFire && cooldownMs > FIRE_BUFFER_MS) bufferedFire = false
                }
            }
        }
    }

    companion object {
        /** Ventana (ms) para bufferizar un disparo soltado justo antes de estar listo. */
        const val FIRE_BUFFER_MS = 120
    }
}
