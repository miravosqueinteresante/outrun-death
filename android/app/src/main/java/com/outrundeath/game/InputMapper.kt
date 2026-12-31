package com.outrundeath.game

import kotlin.math.hypot
import kotlin.math.min

/** Vector del joystick ya mapeado a los controles del juego. */
data class JoystickVector(
    /** Strafe: -1 izquierda .. +1 derecha. */
    val moveX: Float,
    /** Avance: -1 atrás .. +1 adelante. */
    val moveY: Float,
    /** Desplazamiento visual del knob (px) respecto a la base. */
    val knobX: Float,
    val knobY: Float,
)

/**
 * Mapeo puro de gestos táctiles a la entrada del juego.
 * Sin dependencias de Android: se prueba en JVM con JUnit.
 */
object InputMapper {
    /** Radianes de giro por píxel de swipe horizontal. */
    const val TURN_RAD_PER_PX = 0.006f

    private val ZERO = JoystickVector(0f, 0f, 0f, 0f)

    /**
     * Traduce el desplazamiento del dedo respecto a la base del joystick
     * a un vector normalizado (magnitud ≤ 1) con knob limitado al radio.
     */
    fun joystick(dxPx: Float, dyPx: Float, radiusPx: Float): JoystickVector {
        if (radiusPx <= 0f) return ZERO
        val len = hypot(dxPx, dyPx)
        if (len < 1e-4f) return ZERO
        val clamped = min(len, radiusPx)
        val k = clamped / len
        val knobX = dxPx * k
        val knobY = dyPx * k
        return JoystickVector(
            moveX = knobX / radiusPx,
            // Pantalla: +Y hacia abajo; juego: arriba = avanzar.
            moveY = -knobY / radiusPx,
            knobX = knobX,
            knobY = knobY,
        )
    }

    /** Giro en radianes para un delta horizontal de swipe (derecha = girar a la derecha). */
    fun turnRadians(dxPx: Float): Float = dxPx * TURN_RAD_PER_PX

    /** Giro durante fire-and-drag: el arrastre del dedo sobre FIRE gira con la misma sensibilidad. */
    fun fireDragTurn(dxPx: Float): Float = turnRadians(dxPx)

    /** Hit-test de un punto contra un círculo (botón FIRE). */
    fun isInsideCircle(x: Float, y: Float, cx: Float, cy: Float, radiusPx: Float): Boolean {
        val dx = x - cx
        val dy = y - cy
        return dx * dx + dy * dy <= radiusPx * radiusPx
    }
}
