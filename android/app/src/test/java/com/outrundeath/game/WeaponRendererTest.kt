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
    fun hurtEdgeAlphaScalesAndClamps() {
        assertEquals(0, WeaponRenderer.hurtEdgeAlpha(0))
        assertEquals(0, WeaponRenderer.hurtEdgeAlpha(-5))
        assertEquals(110, WeaponRenderer.hurtEdgeAlpha(130))
        assertEquals(110, WeaponRenderer.hurtEdgeAlpha(500))
        val mid = WeaponRenderer.hurtEdgeAlpha(65)
        assertTrue(mid in 50..60)
    }
}
