package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class GameEventsTest {

    @Test
    fun eventCodesMatchFfiContract() {
        assertEquals(1, GameEvents.SHOT)
        assertEquals(2, GameEvents.HIT)
        assertEquals(3, GameEvents.EXPLOSION)
        assertEquals(4, GameEvents.HURT)
        assertEquals(5, GameEvents.PICKUP)
        assertEquals(6, GameEvents.SECTOR_CLEAR)
        assertEquals(7, GameEvents.GAME_OVER)
        assertEquals(8, GameEvents.EXTRACT)
        assertEquals(9, GameEvents.WALL_WARN)
        assertEquals(9, GameEvents.COUNT)
    }

    @Test
    fun everyEventMapsToItsOwnSound() {
        assertEquals(SfxGen.SHOT, GameEvents.soundFor(GameEvents.SHOT))
        assertEquals(SfxGen.HIT, GameEvents.soundFor(GameEvents.HIT))
        assertEquals(SfxGen.EXPLOSION, GameEvents.soundFor(GameEvents.EXPLOSION))
        assertEquals(SfxGen.HURT, GameEvents.soundFor(GameEvents.HURT))
        assertEquals(SfxGen.PICKUP, GameEvents.soundFor(GameEvents.PICKUP))
        assertEquals(SfxGen.SECTOR_CLEAR, GameEvents.soundFor(GameEvents.SECTOR_CLEAR))
        assertEquals(SfxGen.GAME_OVER, GameEvents.soundFor(GameEvents.GAME_OVER))
        assertEquals(SfxGen.EXTRACT, GameEvents.soundFor(GameEvents.EXTRACT))
        assertEquals(SfxGen.WALL_WARN, GameEvents.soundFor(GameEvents.WALL_WARN))
        assertEquals(-1, GameEvents.soundFor(0))
        assertEquals(-1, GameEvents.soundFor(99))

        val sounds = (1..GameEvents.COUNT).map { GameEvents.soundFor(it) }
        assertEquals((0 until SfxGen.COUNT).toSet(), sounds.toSet())
    }

    @Test
    fun hapticsOnlyForImpactRunEndAndWallWarningEvents() {
        assertEquals(10L, GameEvents.hapticMs(GameEvents.SHOT))
        assertEquals(0L, GameEvents.hapticMs(GameEvents.HIT))
        assertEquals(24L, GameEvents.hapticMs(GameEvents.EXPLOSION))
        assertEquals(30L, GameEvents.hapticMs(GameEvents.HURT))
        assertEquals(0L, GameEvents.hapticMs(GameEvents.PICKUP))
        assertEquals(0L, GameEvents.hapticMs(GameEvents.SECTOR_CLEAR))
        assertEquals(60L, GameEvents.hapticMs(GameEvents.GAME_OVER))
        assertEquals(40L, GameEvents.hapticMs(GameEvents.EXTRACT))
        assertEquals(18L, GameEvents.hapticMs(GameEvents.WALL_WARN))
        assertTrue(GameEvents.hapticMs(GameEvents.WALL_WARN) > 0L)
        assertEquals(0L, GameEvents.hapticMs(0))
    }
}
