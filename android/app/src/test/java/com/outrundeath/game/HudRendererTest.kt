package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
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
    fun stateIndexLayoutMatchesFfiContractV03() {
        assertEquals(21, StateIndex.LEN)
        val sample = intArrayOf(
            3, 4, 1500, 2600, 72, 420, 1, 7, 5, 70, 160, 90, 0,
            0, 812, 345, 456, 2, 6045, 2500, 3,
        )
        assertEquals(21, sample.size)
        assertEquals(3, sample[StateIndex.SECTOR])
        assertEquals(4, sample[StateIndex.COMBO])
        assertEquals(1500, sample[StateIndex.COMBO_TIMER_MS])
        assertEquals(2600, sample[StateIndex.SCORE])
        assertEquals(72, sample[StateIndex.HP])
        assertEquals(420, sample[StateIndex.FIRE_COOLDOWN_MS])
        assertEquals(1, sample[StateIndex.GAME_OVER])
        assertEquals(7, sample[StateIndex.KILLS])
        assertEquals(5, sample[StateIndex.ENEMIES_ALIVE])
        assertEquals(70, sample[StateIndex.FLASH_MS])
        assertEquals(160, sample[StateIndex.RECOIL_MS])
        assertEquals(90, sample[StateIndex.HIT_MARKER_MS])
        assertEquals(0, sample[StateIndex.HURT_FLASH_MS])
        assertEquals(0, sample[StateIndex.EXTRACTED])
        assertEquals(812, sample[StateIndex.WALL_DIST_X100])
        assertEquals(345, sample[StateIndex.EXIT_DIST_X100])
        assertEquals(456, sample[StateIndex.ELAPSED_DS])
        assertEquals(2, sample[StateIndex.DEATH_CAUSE])
        assertEquals(6045, sample[StateIndex.WALL_ETA_MS])
        assertEquals(2500, sample[StateIndex.WALL_GRACE_MS])
        assertEquals(3, sample[StateIndex.PELLETS_HIT])
        assertEquals(18, StateIndex.WALL_ETA_MS)
        assertEquals(19, StateIndex.WALL_GRACE_MS)
        assertEquals(20, StateIndex.PELLETS_HIT)
        assertEquals(0, DeathCause.NONE)
        assertEquals(1, DeathCause.KILLED)
        assertEquals(2, DeathCause.BURNED)
    }

    @Test
    fun rankForFollowsScoreThresholds() {
        assertEquals("D", HudRenderer.rankFor(0))
        assertEquals("D", HudRenderer.rankFor(1999))
        assertEquals("C", HudRenderer.rankFor(2000))
        assertEquals("C", HudRenderer.rankFor(3499))
        assertEquals("B", HudRenderer.rankFor(3500))
        assertEquals("B", HudRenderer.rankFor(5499))
        assertEquals("A", HudRenderer.rankFor(5500))
        assertEquals("A", HudRenderer.rankFor(7999))
        assertEquals("S", HudRenderer.rankFor(8000))
        assertEquals("S", HudRenderer.rankFor(25000))
    }

    @Test
    fun formatTimeUsesTenthsAndMinutes() {
        assertEquals("0:00.0", HudRenderer.formatTime(0))
        assertEquals("0:00.5", HudRenderer.formatTime(5))
        assertEquals("0:12.3", HudRenderer.formatTime(123))
        assertEquals("0:59.9", HudRenderer.formatTime(599))
        assertEquals("1:00.0", HudRenderer.formatTime(600))
        assertEquals("1:02.3", HudRenderer.formatTime(623))
        assertEquals("1:30.0", HudRenderer.formatTime(900))
        assertEquals("59:59.9", HudRenderer.formatTime(35999))
        assertEquals("0:00.0", HudRenderer.formatTime(-40))
    }

    @Test
    fun dangerFractionGoesFromEmptyAtRangeToFullOnContact() {
        assertEquals(0f, HudRenderer.dangerFraction(400), 1e-5f)
        assertEquals(0f, HudRenderer.dangerFraction(900), 1e-5f)
        assertEquals(0.5f, HudRenderer.dangerFraction(200), 1e-5f)
        assertEquals(0.75f, HudRenderer.dangerFraction(100), 1e-5f)
        assertEquals(1f, HudRenderer.dangerFraction(0), 1e-5f)
        assertEquals(1f, HudRenderer.dangerFraction(-20), 1e-5f)
    }

    @Test
    fun wallBarFractionIsRemainingTimeRelativeToSixSeconds() {
        assertEquals(6000, HudRenderer.WALL_BAR_REFERENCE_MS)
        assertEquals(1f, HudRenderer.wallBarFraction(0), 1e-5f)
        assertEquals(1f, HudRenderer.wallBarFraction(-100), 1e-5f)
        assertEquals(1f - 1000f / 6000f, HudRenderer.wallBarFraction(1000), 1e-5f)
        assertEquals(1f - 2000f / 6000f, HudRenderer.wallBarFraction(2000), 1e-5f)
        assertEquals(0.5f, HudRenderer.wallBarFraction(3000), 1e-5f)
        assertEquals(0f, HudRenderer.wallBarFraction(6000), 1e-5f)
        assertEquals(0f, HudRenderer.wallBarFraction(6045), 1e-5f)
        assertEquals(0f, HudRenderer.wallBarFraction(12000), 1e-5f)
    }

    @Test
    fun wallIsCriticalOnlyBelowOnePointFiveSeconds() {
        assertEquals(1500, HudRenderer.WALL_CRITICAL_ETA_MS)
        assertTrue(HudRenderer.wallIsCritical(0))
        assertTrue(HudRenderer.wallIsCritical(1499))
        assertFalse(HudRenderer.wallIsCritical(1500))
        assertFalse(HudRenderer.wallIsCritical(6045))
        // En el spawn de S1 la ETA inicial no es crítica.
        assertFalse(HudRenderer.wallIsCritical(6045))
    }

    @Test
    fun startBannerOnlyShowsDuringFirstSecondsOfSectorOne() {
        assertTrue(HudRenderer.showStartBanner(sector = 1, elapsedDs = 0))
        assertTrue(HudRenderer.showStartBanner(sector = 1, elapsedDs = 11))
        assertFalse(HudRenderer.showStartBanner(sector = 1, elapsedDs = 12))
        assertFalse(HudRenderer.showStartBanner(sector = 2, elapsedDs = 0))
        assertFalse(HudRenderer.showStartBanner(sector = 5, elapsedDs = 5))
    }

    @Test
    fun deathCauseLabelsMatchFfiCodes() {
        assertEquals("", HudRenderer.deathCauseLabel(DeathCause.NONE))
        assertEquals("KILLED", HudRenderer.deathCauseLabel(DeathCause.KILLED))
        assertEquals("BURNED", HudRenderer.deathCauseLabel(DeathCause.BURNED))
        assertEquals("", HudRenderer.deathCauseLabel(7))
    }

    @Test
    fun pumpStatusDependsOnFireCooldown() {
        assertEquals("READY", HudRenderer.pumpStatus(0))
        assertEquals("READY", HudRenderer.pumpStatus(-3))
        assertEquals("PUMPING", HudRenderer.pumpStatus(1))
        assertEquals("PUMPING", HudRenderer.pumpStatus(300))
    }
}
