package dev.stride.lab

/** A new finger has no displacement. Only moves within one lifetime count.
 * Pan the drawing at the margins without changing the reported displacement. */
internal class CameraPath {
    var x = 0f
        private set
    var y = 0f
        private set
    var offsetX = 0f
        private set
    var offsetY = 0f
        private set
    private var placed = false

    fun reset() {
        x = 0f
        y = 0f
        placed = false
    }

    fun move(deltaX: Float, deltaY: Float) {
        x += deltaX
        y += deltaY
    }

    fun follow(width: Float, height: Float, anchorX: Float, anchorY: Float) {
        if (!placed) {
            offsetX = anchorX * width
            offsetY = anchorY * height
            placed = true
        }
        offsetX = offsetX.coerceIn(.07f * width - x, .9f * width - x)
        offsetY = offsetY.coerceIn(.24f * height - y, .9f * height - y)
    }
}
