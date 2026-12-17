package dev.stride.lab

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CameraPathTest {
    private val path = CameraPath()
    private fun frame() = path.follow(1920f, 1080f, .5661f, .5526f)

    @Test fun diagonalContinuesAfterTouchBoundary() {
        frame()
        val origin = path.offsetX
        path.move(576f, -120f)
        frame()
        val before = path.x + path.offsetX
        assertEquals(origin + 576f, before, .001f)
        // UP at the edge, then DOWN at LOOK, with no movement in between.
        frame()
        assertEquals(before, path.x + path.offsetX, 0f)
        path.move(3f, -1f)
        frame()
        assertEquals(before + 3f, path.x + path.offsetX, .001f)
        assertEquals(-121f, path.y, 0f)
    }

    @Test fun scrollingAndReversalNeverResetDisplacement() {
        frame()
        var px = path.offsetX
        var py = path.offsetY
        repeat(100_000) { i ->
            val sign = if (i % 4000 < 2000) 1f else -1f
            path.move(4f * sign, -3f * sign)
            frame()
            val x = path.x + path.offsetX
            val y = path.y + path.offsetY
            assertTrue((x - px) * sign in -.001f..4.001f)
            assertTrue((py - y) * sign in -.001f..3.001f)
            px = x
            py = y
        }
        assertEquals(0f, path.x, 0f)
        assertEquals(0f, path.y, 0f)
        path.move(12000f, -2600f)
        frame()
        path.reset()
        frame()
        assertEquals(.5661f * 1920f, path.x + path.offsetX, .001f)
        assertEquals(.5526f * 1080f, path.y + path.offsetY, .001f)
    }
}
