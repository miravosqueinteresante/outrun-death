package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class InputStateTest {

    @Test
    fun movePersistsBetweenFrames() {
        val state = InputState()
        val out = FrameInput()
        state.setMove(0.5f, -0.25f)

        state.consume(out)
        assertEquals(0.5f, out.moveX, 1e-5f)
        assertEquals(-0.25f, out.moveY, 1e-5f)

        // Sin nuevo setMove, el movimiento sigue activo en el siguiente frame.
        state.consume(out)
        assertEquals(0.5f, out.moveX, 1e-5f)
        assertEquals(-0.25f, out.moveY, 1e-5f)
    }

    @Test
    fun turnIsConsumedOnce() {
        val state = InputState()
        val out = FrameInput()
        state.addTurn(0.2f)
        state.addTurn(0.1f)

        state.consume(out)
        assertEquals(0.3f, out.turn, 1e-5f)

        // El segundo frame no repite el giro.
        state.consume(out)
        assertEquals(0f, out.turn, 1e-5f)
    }

    @Test
    fun firePersistsWhileHeldUntilReleased() {
        val state = InputState()
        val out = FrameInput()
        assertFalse(out.fire)

        state.setFiring(true)
        state.consume(out)
        assertTrue("FIRE debe disparar en el frame en que se pulsa", out.fire)
        // Sin soltar, el siguiente frame sigue disparando (el cooldown 600 ms lo marca Rust).
        state.consume(out)
        assertTrue("FIRE held sigue activo", out.fire)

        state.setFiring(false)
        state.consume(out)
        assertFalse("Sin FIRE pulsado no se dispara (sin auto-fire)", out.fire)
        state.consume(out)
        assertFalse(out.fire)
    }

    @Test
    fun resetClearsEverything() {
        val state = InputState()
        val out = FrameInput()
        state.setMove(1f, 1f)
        state.addTurn(0.4f)
        state.setFiring(true)

        state.reset()
        state.consume(out)
        assertEquals(0f, out.moveX, 1e-5f)
        assertEquals(0f, out.moveY, 1e-5f)
        assertEquals(0f, out.turn, 1e-5f)
        assertFalse(out.fire)
    }
}
