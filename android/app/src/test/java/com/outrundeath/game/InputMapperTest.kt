package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.hypot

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
        val right = InputMapper.joystick(100f, 0f, 100f)
        assertEquals(1f, right.moveX, eps)
        assertEquals(0f, right.moveY, eps)
        assertEquals(100f, right.knobX, eps)
        assertEquals(0f, right.knobY, eps)

        val up = InputMapper.joystick(0f, -100f, 100f)
        assertEquals(0f, up.moveX, eps)
        assertEquals(1f, up.moveY, eps)
        assertEquals(0f, up.knobX, eps)
        assertEquals(-100f, up.knobY, eps)
    }

    @Test
    fun joystickDeadzoneIsRadialAndSnapsToZero() {
        assertEquals(0.15f, InputMapper.DEADZONE, eps)
        val inside = listOf(
            Triple(0f, 0f, 100f),
            Triple(10f, 0f, 100f),
            Triple(15f, 0f, 100f), // borde exacto de la deadzone
            Triple(0f, -14.9f, 100f),
            Triple(10f, 10f, 100f), // 14.14 < 15 en radial
        )
        for ((dx, dy, r) in inside) {
            val v = InputMapper.joystick(dx, dy, r)
            assertEquals("moveX ($dx,$dy)", 0f, v.moveX, eps)
            assertEquals("moveY ($dx,$dy)", 0f, v.moveY, eps)
            assertEquals("knobX ($dx,$dy)", 0f, v.knobX, eps)
            assertEquals("knobY ($dx,$dy)", 0f, v.knobY, eps)
        }
    }

    @Test
    fun joystickRescalesOutsideDeadzone() {
        // 57.5 px de 100 = 0.575 → (0.575 - 0.15) / 0.85 = 0.5
        val half = InputMapper.joystick(57.5f, 0f, 100f)
        assertEquals(0.5f, half.moveX, eps)
        assertEquals(0f, half.moveY, eps)
        // El knob sigue al dedo (sin reescalar) para no despegarse visualmente.
        assertEquals(57.5f, half.knobX, eps)

        // Justo fuera de la deadzone: magnitud pequeña pero > 0.
        val justOut = InputMapper.joystick(20f, 0f, 100f)
        assertEquals((0.20f - 0.15f) / 0.85f, justOut.moveX, eps)

        // Diagonal: la deadzone es radial y la dirección se conserva.
        val k = 0.575f / kotlin.math.sqrt(2f)
        val diag = InputMapper.joystick(k * 100f, -k * 100f, 100f)
        val expected = 0.5f * 0.70710678f
        assertEquals(expected, diag.moveX, 1e-3f)
        assertEquals(expected, diag.moveY, 1e-3f)
        assertEquals(0.5f, hypot(diag.moveX, diag.moveY), 1e-3f)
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
