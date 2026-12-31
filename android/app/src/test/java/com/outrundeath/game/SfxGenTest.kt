package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

class SfxGenTest {

    @Test
    fun allSoundsHaveExpectedCountAndDurations() {
        val all = SfxGen.all()
        assertEquals(9, SfxGen.COUNT)
        assertEquals(SfxGen.COUNT, all.size)
        // shot, hit, explosion, hurt, pickup, sectorClear, gameOver, extract, wallWarn
        val expectedSamples = listOf(90, 55, 380, 170, 140, 300, 520, 560, 180)
            .map { SfxGen.SAMPLE_RATE * it / 1000 }
        for (i in 0 until SfxGen.COUNT) {
            assertEquals("sound $i", expectedSamples[i], all[i].size)
        }
    }

    @Test
    fun shotSfxIsShortenedToNinetyMs() {
        assertEquals(SfxGen.SAMPLE_RATE * 90 / 1000, SfxGen.shot().size)
    }

    @Test
    fun wallWarnHasOwnIndexAndDuration() {
        assertEquals(8, SfxGen.WALL_WARN)
        assertEquals(SfxGen.SAMPLE_RATE * 180 / 1000, SfxGen.wallWarn().size)
        assertTrue(SfxGen.wallWarn().contentEquals(SfxGen.all()[SfxGen.WALL_WARN]))
    }

    @Test
    fun synthesisIsDeterministic() {
        for (i in 0 until SfxGen.COUNT) {
            assertTrue("sound $i", SfxGen.all()[i].contentEquals(SfxGen.all()[i]))
        }
    }

    @Test
    fun soundsAreAudibleAndBoundedWithoutHardClipping() {
        for ((index, sound) in SfxGen.all().withIndex()) {
            var peak = 0
            for (s in sound) {
                val a = abs(s.toInt())
                if (a > peak) peak = a
            }
            assertTrue("sonido $index: peak demasiado bajo: $peak", peak > 3000)
            assertTrue("sonido $index: peak saturado: $peak", peak < 32767)
        }
    }

    @Test
    fun soundsStartAndEndNearSilence() {
        for (sound in SfxGen.all()) {
            assertTrue("inicio con clic: ${sound.first()}", abs(sound.first().toInt()) < 200)
            assertTrue("fin con clic: ${sound.last()}", abs(sound.last().toInt()) < 200)
        }
    }

    @Test
    fun distinctSoundsAreDifferent() {
        val all = SfxGen.all()
        for (i in 0 until SfxGen.COUNT) {
            for (j in i + 1 until SfxGen.COUNT) {
                assertFalse("sonidos $i y $j idénticos", all[i].contentEquals(all[j]))
            }
        }
    }

    @Test
    fun soundIndicesRemainUnique() {
        val indices = listOf(
            SfxGen.SHOT, SfxGen.HIT, SfxGen.EXPLOSION, SfxGen.HURT,
            SfxGen.PICKUP, SfxGen.SECTOR_CLEAR, SfxGen.GAME_OVER, SfxGen.EXTRACT,
            SfxGen.WALL_WARN,
        )
        assertEquals(SfxGen.COUNT, indices.toSet().size)
        assertEquals((0 until SfxGen.COUNT).toSet(), indices.toSet())
    }
}
