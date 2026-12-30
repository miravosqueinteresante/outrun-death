package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Test

class HudRendererTest {

    @Test
    fun comboMultiplierIsAtLeastOne() {
        assertEquals(1, HudRenderer.comboMultiplier(0))
        assertEquals(1, HudRenderer.comboMultiplier(1))
        assertEquals(2, HudRenderer.comboMultiplier(2))
        assertEquals(5, HudRenderer.comboMultiplier(5))
    }

    @Test
    fun comboBarFractionTracksThreeSecondWindow() {
        assertEquals(0f, HudRenderer.comboBarFraction(0, 3000), 1e-5f)
        assertEquals(0f, HudRenderer.comboBarFraction(3, 0), 1e-5f)
        assertEquals(0.5f, HudRenderer.comboBarFraction(3, 1500), 1e-5f)
        assertEquals(1f, HudRenderer.comboBarFraction(3, 3000), 1e-5f)
        // Valores fuera de rango se saturan.
        assertEquals(1f, HudRenderer.comboBarFraction(3, 9000), 1e-5f)
        assertEquals(0f, HudRenderer.comboBarFraction(3, -50), 1e-5f)
    }

    @Test
    fun stateIndexLayoutMatchesFfiContract() {
        assertEquals(13, StateIndex.LEN)
        val sample = intArrayOf(3, 4, 1500, 2600, 72, 0, 1, 7, 5, 70, 160, 90, 0)
        assertEquals(3, sample[StateIndex.WAVE])
        assertEquals(4, sample[StateIndex.COMBO])
        assertEquals(1500, sample[StateIndex.COMBO_TIMER_MS])
        assertEquals(2600, sample[StateIndex.SCORE])
        assertEquals(72, sample[StateIndex.HP])
        assertEquals(0, sample[StateIndex.DASH_COOLDOWN_MS])
        assertEquals(1, sample[StateIndex.GAME_OVER])
        assertEquals(7, sample[StateIndex.KILLS])
        assertEquals(5, sample[StateIndex.ENEMIES_ALIVE])
        assertEquals(70, sample[StateIndex.FLASH_MS])
        assertEquals(160, sample[StateIndex.RECOIL_MS])
        assertEquals(90, sample[StateIndex.HIT_MARKER_MS])
        assertEquals(0, sample[StateIndex.HURT_FLASH_MS])
    }
}
