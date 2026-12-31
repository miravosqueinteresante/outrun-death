package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class InputMapperTest {

    private val eps = 1e-4f

    @Test
    fun centeredJoystickIsZero() {
        val v = InputMapper.joystick(0f, 0f, 100f)
        assertEquals(0f, v.moveX, eps)
        assertEquals(0f, v.moveY, eps)
        assertEquals(0f, v.knobX, eps)
        assertEquals(0f, v.knobY, eps)
    }

    @Test
    fun joystickMapsRightToStrafeAndUpToForward() {
        val right = InputMapper.joystick(50f, 0f, 100f)
        assertEquals(0.5f, right.moveX, eps)
        assertEquals(0f, right.moveY, eps)
        assertEquals(50f, right.knobX, eps)
        assertEquals(0f, right.knobY, eps)

        val up = InputMapper.joystick(0f, -80f, 100f)
        assertEquals(0f, up.moveX, eps)
        assertEquals(0.8f, up.moveY, eps)
        assertEquals(0f, up.knobX, eps)
        assertEquals(-80f, up.knobY, eps)
    }

    @Test
    fun joystickClampsToRadiusAndNormalizesKnob() {
        val v = InputMapper.joystick(300f, 400f, 100f) // magnitud 500
        assertEquals(0.6f, v.moveX, eps)
        assertEquals(-0.8f, v.moveY, eps)
        assertEquals(60f, v.knobX, eps)
        assertEquals(80f, v.knobY, eps)
        // El vector de movimiento queda dentro del círculo unidad.
        assertTrue(v.moveX * v.moveX + v.moveY * v.moveY <= 1.0f + eps)
    }

    @Test
    fun joystickWithInvalidRadiusIsZero() {
        val v = InputMapper.joystick(30f, -40f, 0f)
        assertEquals(0f, v.moveX, eps)
        assertEquals(0f, v.moveY, eps)
    }

    @Test
    fun turnScalesWithHorizontalSwipe() {
        assertEquals(0.6f, InputMapper.turnRadians(100f), eps)
        assertEquals(-0.3f, InputMapper.turnRadians(-50f), eps)
        assertEquals(0f, InputMapper.turnRadians(0f), eps)
        // Sensibilidad: ~380 px ≈ 130°.
        assertEquals(2.28f, InputMapper.turnRadians(380f), 0.01f)
    }

    @Test
    fun fireDragTurnsWithSameSensitivityAsSwipe() {
        assertEquals(
            InputMapper.turnRadians(64f),
            InputMapper.fireDragTurn(64f),
            eps,
        )
        assertEquals(
            InputMapper.turnRadians(-25f),
            InputMapper.fireDragTurn(-25f),
            eps,
        )
        assertEquals(0f, InputMapper.fireDragTurn(0f), eps)
    }

    @Test
    fun circleHitTestForFireButton() {
        assertTrue(InputMapper.isInsideCircle(100f, 100f, 100f, 100f, 40f))
        assertTrue(InputMapper.isInsideCircle(120f, 120f, 100f, 100f, 40f))
        assertFalse(InputMapper.isInsideCircle(140f, 141f, 100f, 100f, 40f))
        assertFalse(InputMapper.isInsideCircle(0f, 0f, 100f, 100f, 40f))
    }
}
