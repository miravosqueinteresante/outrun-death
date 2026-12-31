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
        // Sin soltar, el siguiente frame sigue disparando (el cooldown 300 ms lo marca Rust).
        state.consume(out)
        assertTrue("FIRE held sigue activo", out.fire)

        state.setFiring(false)
        // Recién disparado (cooldown 300 ms > buffer 120 ms): soltar no añade disparo.
        state.consume(out, 300)
        assertFalse("Sin FIRE pulsado no se dispara (sin auto-fire)", out.fire)
        state.consume(out, 250)
        assertFalse(out.fire)
    }

    @Test
    fun releaseJustBeforeReadyBuffersOneShot() {
        assertEquals(120, InputState.FIRE_BUFFER_MS)
        val state = InputState()
        val out = FrameInput()
        state.setFiring(true)
        state.consume(out, 100)
        assertTrue(out.fire)

        // Se suelta con 80 ms de cooldown restante (≤ 120): queda bufferizado.
        state.setFiring(false)
        state.consume(out, 80)
        assertFalse("aún en cooldown", out.fire)
        state.consume(out, 40)
        assertFalse(out.fire)
        // Al llegar a 0 se dispara exactamente una vez.
        state.consume(out, 0)
        assertTrue("el buffer dispara al llegar a 0", out.fire)
        state.consume(out, 0)
        assertFalse("solo una vez", out.fire)
        state.consume(out, 300)
        assertFalse(out.fire)
    }

    @Test
    fun releaseWithLongCooldownDoesNotBuffer() {
        val state = InputState()
        val out = FrameInput()
        state.setFiring(true)
        state.consume(out, 300)
        assertTrue(out.fire)

        state.setFiring(false)
        state.consume(out, 121)
        assertFalse(out.fire)
        state.consume(out, 0)
        assertFalse("cooldown 121 > 120 no bufferiza", out.fire)

        // En el límite exacto (120 ms) sí bufferiza.
        state.setFiring(true)
        state.consume(out, 0)
        assertTrue(out.fire)
        state.setFiring(false)
        state.consume(out, 120)
        assertFalse(out.fire)
        state.consume(out, 0)
        assertTrue(out.fire)
        state.consume(out, 0)
        assertFalse(out.fire)
    }

    @Test
    fun quickTapBetweenFramesUsesBuffer() {
        val state = InputState()
        val out = FrameInput()
        // Toque completo entre dos frames (pulsar y soltar sin consume intermedio).
        state.setFiring(true)
        state.setFiring(false)
        state.consume(out, 50)
        assertFalse(out.fire)
        state.consume(out, 0)
        assertTrue("el toque bufferizado dispara al estar listo", out.fire)
        state.consume(out, 0)
        assertFalse(out.fire)

        // Toque con cooldown largo: se descarta.
        state.setFiring(true)
        state.setFiring(false)
        state.consume(out, 200)
        assertFalse(out.fire)
        state.consume(out, 0)
        assertFalse(out.fire)
    }

    @Test
    fun resetClearsEverything() {
        val state = InputState()
        val out = FrameInput()
        state.setMove(1f, 1f)
        state.addTurn(0.4f)
        state.setFiring(true)
        state.consume(out, 50)
        state.setFiring(false)
        state.consume(out, 50) // deja un disparo bufferizado

        state.reset()
        state.consume(out, 0)
        assertEquals(0f, out.moveX, 1e-5f)
        assertEquals(0f, out.moveY, 1e-5f)
        assertEquals(0f, out.turn, 1e-5f)
        assertFalse("reset limpia el buffer de FIRE", out.fire)
    }
}
