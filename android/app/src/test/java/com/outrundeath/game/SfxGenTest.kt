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
        assertEquals(SfxGen.COUNT, all.size)
        val expectedSamples = listOf(110, 55, 380, 170, 150, 140, 300, 520)
            .map { SfxGen.SAMPLE_RATE * it / 1000 }
        for (i in 0 until SfxGen.COUNT) {
            assertEquals("sound $i", expectedSamples[i], all[i].size)
        }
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
}
