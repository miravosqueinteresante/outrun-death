package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class WeaponRendererTest {

    @Test
    fun recoilOffsetIsZeroWithoutRecoilAndClamped() {
        assertEquals(120f, WeaponRenderer.SHOT_RECOIL_MS, 1e-4f)
        assertEquals(0f, WeaponRenderer.recoilOffsetPx(0, 720f), 1e-4f)
        assertEquals(0f, WeaponRenderer.recoilOffsetPx(-10, 720f), 1e-4f)
        // Retroceso máximo: 7.5% de la altura.
        assertEquals(54f, WeaponRenderer.recoilOffsetPx(120, 720f), 1e-3f)
        // Se satura por encima de la duración máxima.
        assertEquals(54f, WeaponRenderer.recoilOffsetPx(170, 720f), 1e-3f)
        assertEquals(54f, WeaponRenderer.recoilOffsetPx(999, 720f), 1e-3f)
        // Mitad del retroceso → mitad del desplazamiento.
        assertEquals(27f, WeaponRenderer.recoilOffsetPx(60, 720f), 1e-2f)
    }

    @Test
    fun pumpMatchesThreeHundredMsCooldown() {
        assertEquals(300, WeaponRenderer.SHOTGUN_COOLDOWN_MS)
        // En reposo (sin cooldown) o recién disparado, la bomba está arriba.
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(0, 1000f), 1e-4f)
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(-10, 1000f), 1e-4f)
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(300, 1000f), 1e-4f)
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(9999, 1000f), 1e-4f)
        // Los primeros 70 ms tras disparar son de retroceso, sin bombeo aún.
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(300 - 70, 1000f), 1e-4f)
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(300 - 50, 1000f), 1e-4f)
        // A mitad de bajada (age 120 ms): 50% del recorrido.
        assertEquals(42.5f, WeaponRenderer.pumpOffsetPx(300 - 120, 1000f), 1e-2f)
        // Fondo de la corredera a los 170 ms: 8,5% de la altura.
        assertEquals(85f, WeaponRenderer.pumpOffsetPx(300 - 170, 1000f), 1e-2f)
        // A mitad de subida (age 230 ms): de nuevo 50%.
        assertEquals(42.5f, WeaponRenderer.pumpOffsetPx(300 - 230, 1000f), 1e-2f)
        // Al final del bombeo (age 290 ms) ya está arriba.
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(300 - 290, 1000f), 1e-4f)
        assertEquals(0f, WeaponRenderer.pumpOffsetPx(300 - 295, 1000f), 1e-4f)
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
    fun wallDangerAlphaUsesEtaBelowOnePointFiveSeconds() {
        assertEquals(90, WeaponRenderer.wallDangerAlpha(0))
        assertEquals(90, WeaponRenderer.wallDangerAlpha(-10))
        assertEquals(45, WeaponRenderer.wallDangerAlpha(750))
        assertEquals(0, WeaponRenderer.wallDangerAlpha(1500))
        assertEquals(0, WeaponRenderer.wallDangerAlpha(6000))
        // En el spawn de S1 (ETA ~6 s) no hay tinte rojo permanente.
        assertEquals(0, WeaponRenderer.wallDangerAlpha(6045))
    }

    @Test
    fun hitMarkerScaleGrowsWithPellets() {
        assertEquals(1f, WeaponRenderer.hitMarkerScale(0), 1e-4f)
        assertEquals(1f, WeaponRenderer.hitMarkerScale(1), 1e-4f)
        assertEquals(1.2f, WeaponRenderer.hitMarkerScale(3), 1e-4f)
        assertEquals(1.4f, WeaponRenderer.hitMarkerScale(5), 1e-4f)
        assertEquals(1.4f, WeaponRenderer.hitMarkerScale(9), 1e-4f)
        assertTrue(
            WeaponRenderer.hitMarkerScale(5) > WeaponRenderer.hitMarkerScale(1),
        )
    }
}
