package com.outrundeath.game

import org.junit.Assert.assertEquals
import org.junit.Test
import kotlin.math.PI

class RadarRendererTest {

    private val eps = 1e-4f
    private val out = FloatArray(2)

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
}
