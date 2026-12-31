package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class WeaponRendererTest {

    @Test
    fun recoilOffsetIsZeroWithoutRecoilAndClamped() {
        assertEquals(0f, WeaponRenderer.recoilOffsetPx(0, 720f), 1e-4f)
        assertEquals(0f, WeaponRenderer.recoilOffsetPx(-10, 720f), 1e-4f)
        // Retroceso máximo: 7.5% de la altura.
        assertEquals(54f, WeaponRenderer.recoilOffsetPx(170, 720f), 1e-3f)
        // Se satura por encima de la duración máxima.
        assertEquals(54f, WeaponRenderer.recoilOffsetPx(999, 720f), 1e-3f)
        // Mitad del retroceso → mitad del desplazamiento.
        assertEquals(27f, WeaponRenderer.recoilOffsetPx(85, 720f), 1e-2f)
    }

    @Test
    fun pumpStartsAndEndsAtRestWithFullTravelInBetween() {
        // En reposo (sin cooldown) o recién disparado, la bomba está arriba.
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(0, 1000f), 1e-4f)
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(-10, 1000f), 1e-4f)
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(600, 1000f), 1e-4f)
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(9999, 1000f), 1e-4f)
        // Los primeros 140 ms tras disparar son de retroceso, sin bombeo aún.
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(600 - 100, 1000f), 1e-4f)
        // A mitad de bajada (240 ms): 50% del recorrido.
        assertEquals(42.5f, WeaponRenderer.pumpOffsetPx(600 - 240, 1000f), 1e-2f)
        // Fondo de la corredera a los 340 ms: 8,5% de la altura.
        assertEquals(85f, WeaponRenderer.pumpOffsetPx(600 - 340, 1000f), 1e-2f)
        // A mitad de subida (455 ms): de nuevo 50%.
        assertEquals(42.5f, WeaponRenderer.pumpOffsetPx(600 - 455, 1000f), 1e-2f)
        // Al final del bombeo (590 ms) ya está arriba.
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(600 - 590, 1000f), 1e-4f)
    }

    @Test
    fun flashScalePulsesAndClamps() {
        assertEquals(0.78f, WeaponRenderer.flashScale(0), 1e-4f)
        assertEquals(0.94f, WeaponRenderer.flashScale(35), 1e-4f)
        assertEquals(1.10f, WeaponRenderer.flashScale(70), 1e-4f)
        assertEquals(1.10f, WeaponRenderer.flashScale(999), 1e-4f)
    }

    @Test
    fun hurtEdgeAlphaScalesAndClamps() {
        assertEquals(0, WeaponRenderer.hurtEdgeAlpha(0))
        assertEquals(0, WeaponRenderer.hurtEdgeAlpha(-5))
        assertEquals(110, WeaponRenderer.hurtEdgeAlpha(130))
        assertEquals(110, WeaponRenderer.hurtEdgeAlpha(500))
        val mid = WeaponRenderer.hurtEdgeAlpha(65)
        assertTrue(mid in 50..60)
    }

    @Test
    fun wallDangerAlphaRisesOnlyWithinDangerRadius() {
        assertEquals(70, WeaponRenderer.wallDangerAlpha(0))
        assertEquals(70, WeaponRenderer.wallDangerAlpha(-10))
        assertEquals(35, WeaponRenderer.wallDangerAlpha(125))
        assertEquals(0, WeaponRenderer.wallDangerAlpha(250))
        assertEquals(0, WeaponRenderer.wallDangerAlpha(800))
    }
}
