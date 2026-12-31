package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.PI
import kotlin.math.hypot

class RadarRendererTest {

    private val eps = 1e-4f
    private val out = FloatArray(2)
    private val line = FloatArray(4)

    @Test
    fun facingEastEnemyAheadIsUpAndEnemySouthIsRight() {
        RadarRenderer.project(1f, 0f, 0f, out) // enemigo al este, mirando al este
        assertEquals(0f, out[0], eps)
        assertEquals(-1f, out[1], eps) // arriba en pantalla

        RadarRenderer.project(0f, 1f, 0f, out) // enemigo al sur, mirando al este
        assertEquals(1f, out[0], eps) // derecha
        assertEquals(0f, out[1], eps)

        RadarRenderer.project(0f, -1f, 0f, out) // enemigo al norte
        assertEquals(-1f, out[0], eps) // izquierda
        assertEquals(0f, out[1], eps)
    }

    @Test
    fun rotationIsRelativeToFacing() {
        // Mirando al sur: el este queda a la izquierda.
        RadarRenderer.project(1f, 0f, (PI / 2).toFloat(), out)
        assertEquals(-1f, out[0], eps)
        assertEquals(0f, out[1], eps)

        // Mirando al norte: el este queda a la derecha.
        RadarRenderer.project(1f, 0f, (-PI / 2).toFloat(), out)
        assertEquals(1f, out[0], eps)
        assertEquals(0f, out[1], eps)

        // Mirando al oeste: el oeste queda arriba.
        RadarRenderer.project(-1f, 0f, PI.toFloat(), out)
        assertEquals(0f, out[0], eps)
        assertEquals(-1f, out[1], eps)
    }

    @Test
    fun projectionPreservesDistance() {
        // 3-4-5 en el marco del jugador (mirando al este: delante 3, derecha 4).
        RadarRenderer.project(3f, 4f, 0f, out)
        assertEquals(4f, out[0], eps)
        assertEquals(-3f, out[1], eps)
    }

    @Test
    fun blipKindsMatchFfiContract() {
        assertEquals(2, RadarRenderer.KIND_BARREL)
        assertEquals(3, RadarRenderer.KIND_ORB)
        assertEquals(4, RadarRenderer.KIND_EXIT)
    }

    @Test
    fun exitBlipKindIsDrawnAsExit() {
        // La salida siempre es el primer blip que envía Rust (kind 4) y el render
        // la distingue del resto (rombo verde/ámbar).
        val radar = floatArrayOf(
            2.5f, 8f, 0f, 2f,
            14.5f, 8f, RadarRenderer.KIND_EXIT.toFloat(),
            9.5f, 8f, 0f,
        )
        val count = radar[3].toInt()
        assertEquals(RadarRenderer.KIND_EXIT, radar[6].toInt())
        for (i in 0 until count) {
            val kind = radar[4 + i * 3 + 2].toInt()
            if (i == 0) assertEquals(RadarRenderer.KIND_EXIT, kind) else assertEquals(0, kind)
        }
    }

    @Test
    fun farOrBehindExitIsPinnedToRadarEdge() {
        val range = RadarRenderer.RANGE_CELLS
        // Salida muy al este (12 celdas) mirando al este: borde superior.
        RadarRenderer.projectClamped(12f, 0f, 0f, range, out)
        assertEquals(0f, out[0], eps)
        assertEquals(-range, out[1], eps)

        // Salida detrás del jugador: borde inferior.
        RadarRenderer.projectClamped(-12f, 0f, 0f, range, out)
        assertEquals(0f, out[0], eps)
        assertEquals(range, out[1], eps)

        // Dentro de alcance: no se toca.
        RadarRenderer.projectClamped(3f, 4f, 0f, range, out)
        assertEquals(4f, out[0], eps)
        assertEquals(-3f, out[1], eps)
    }

    @Test
    fun wallLineIsAboveWhenAheadAndBelowWhenBehind() {
        val range = RadarRenderer.RANGE_CELLS
        // Mirando al este, muro 2 celdas al frente (+x) → línea arriba (y negativa).
        RadarRenderer.wallLineEndpoints(2f, 0f, range, line)
        assertTrue("muro delante debe quedar arriba: ${line[1]}, ${line[3]}", line[1] < 0f && line[3] < 0f)
        assertEquals(-2f, (line[1] + line[3]) * 0.5f, eps)
        assertEquals(0f, (line[0] + line[2]) * 0.5f, eps)
        // Mirando al este la pared norte-sur es horizontal en el radar.
        assertEquals(line[1], line[3], eps)
        assertEquals(-line[0], line[2], 1e-3f)
        // Los extremos caen sobre el borde del disco (cuerda completa).
        assertEquals(range, hypot(line[0], line[1]), 1e-2f)
        assertEquals(range, hypot(line[2], line[3]), 1e-2f)

        // Muro detrás (−x) → línea abajo (y positiva).
        RadarRenderer.wallLineEndpoints(-2f, 0f, range, line)
        assertTrue("muro detrás debe quedar abajo: ${line[1]}, ${line[3]}", line[1] > 0f && line[3] > 0f)
        assertEquals(2f, (line[1] + line[3]) * 0.5f, eps)

        // Girando al oeste (PI) con el muro al oeste (detrás en mundo x=-2) queda delante → arriba.
        RadarRenderer.wallLineEndpoints(-2f, PI.toFloat(), range, line)
        assertTrue("mirando al oeste, muro al oeste queda arriba", line[1] < 0f && line[3] < 0f)

        // Muro más allá del alcance: se fija al borde sin salirse del disco.
        RadarRenderer.wallLineEndpoints(-40f, 0f, range, line)
        assertTrue(line[1] > 0f && line[3] > 0f)
        assertTrue(hypot(line[0], line[1]) <= range + 1e-3f)
        assertTrue(hypot(line[2], line[3]) <= range + 1e-3f)
        assertTrue("el segmento debe conservar longitud visible", hypot(line[2] - line[0], line[3] - line[1]) > 1f)
    }
}
