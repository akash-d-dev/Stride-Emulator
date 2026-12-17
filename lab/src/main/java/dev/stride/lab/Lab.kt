package dev.stride.lab

import android.app.Activity
import android.content.*
import android.os.Build
import android.graphics.*
import android.os.Bundle
import android.view.*
import android.util.Log

class Lab : Activity() {
    private lateinit var surface: Surface
    private val layout = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val data = intent.getStringExtra("points")?.split(",") ?: return
            if (data.size != 9) return
            val values = FloatArray(data.size)
            for (i in data.indices) {
                val v=data[i].toFloatOrNull() ?: return
                if (v !in 0f..1f) return
                values[i]=v
            }
            val starts = intent.getStringExtra("look_starts")?.split(",") ?: emptyList()
            // Nine LOOK origins per mode. Older launchers only supplied one set.
            if (starts.isNotEmpty() && starts.size != 18 && starts.size != 36) return
            val origins = IntArray(starts.size)
            for (i in starts.indices) {
                origins[i] = starts[i].toIntOrNull()?.takeIf { it in 0..4096 } ?: return
            }
            surface.configure(values, intent.getBooleanExtra("drag", false), origins)
            resultCode=1
        }
    }
    override fun onDestroy() {
        unregisterReceiver(layout)
        super.onDestroy()
    }
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = 5894
        // The AVD can expose a 90 Hz mode yet render at its 45 Hz divisor
        // when the foreground window supplies no refresh preference.
        @Suppress("DEPRECATION")
        val physicalHz = windowManager.defaultDisplay.mode.refreshRate
        window.attributes = window.attributes.apply { preferredRefreshRate = physicalHz }
        surface=Surface(this)
        setContentView(surface)
        val filter=IntentFilter("dev.stride.lab.LAYOUT")
        // Accept only privileged senders such as the local development shell.
        if (Build.VERSION.SDK_INT >= 33) {
            registerReceiver(layout, filter, "android.permission.DUMP", null, RECEIVER_EXPORTED)
        } else {
            registerReceiver(layout, filter, "android.permission.DUMP", null)
        }
    }
}

// Store full segments. Wrapping evicts one old segment, and lifting a
// contact never adds a line between the old endpoint and the next DOWN.
private class Trail(segments: Int) {
    private val lines = FloatArray(segments * 4)
    private var next = 0
    private var used = 0
    fun clear() {
        next = 0
        used = 0
    }
    fun add(x0: Float, y0: Float, x1: Float, y1: Float) {
        lines[next] = x0
        lines[next+1] = y0
        lines[next+2] = x1
        lines[next+3] = y1
        next = (next + 4) % lines.size
        used = minOf(lines.size, used + 4)
    }
    fun draw(canvas: Canvas, paint: Paint) {
        var start = (next + lines.size - used) % lines.size
        var left = used
        while (left > 0) {
            val count = minOf(left, lines.size - start, lines.size / 8)
            paint.alpha = 255 - 220 * (left - count) / lines.size
            canvas.drawLines(lines, start, count, paint)
            start = (start + count) % lines.size
            left -= count
        }
        paint.alpha = 255
    }
}
private class Finger {
    val trail = Trail(64)
    var x = 0f
    var y = 0f
    var role = -1
    var life = 0
    var active = false
}
private class Surface(activity: Activity) : View(activity) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val fingers = Array(32) { Finger() }
    private val touchTrail = Trail(1024)
    private val cameraTrail = Trail(1024)
    private val path = CameraPath()
    private var showTouch = false
    private val presses = IntArray(4)
    private val flashUntil = LongArray(4)
    private val badges = arrayOf("", "", "MAIN    0", "SCOPE    0")
    private var points=floatArrayOf(.5661f,.5526f,.2596f,.7885f,.8733f,.6381f,.9727f,.5656f,.091f)
    private val labels=arrayOf("LOOK","MOVE","MAIN","SCOPE")
    private var dragFire = false
    private var lookStarts = IntArray(0)
    fun configure(values: FloatArray, drag: Boolean, origins: IntArray) {
        lookStarts = origins
        dragFire = drag
        points=values
        touchTrail.clear()
        cameraTrail.clear()
        path.reset()
        presses.fill(0)
        flashUntil.fill(0)
        for (k in 2..3) badges[k] = "${labels[k]}    0"
    }
    private fun role(x:Float,y:Float): Int {
        var winner=-1
        var distance=height*height*.0016f
        for (k in 0..3) {
            val ex=points[2*k]*width-x
            val ey=points[2*k+1]*height-y
            val score=ex*ex+ey*ey
            if (score<distance) {distance=score;winner=k}
        }
        for (i in lookStarts.indices step 2) {
            val ex = lookStarts[i] - x
            val ey = lookStarts[i+1] - y
            if (ex*ex + ey*ey < 4f) return 0
        }
        return winner
    }
    private var serial = 0
    private var camera = -1
    private val dx get() = path.x
    private val dy get() = path.y
    private var last = 0L
    private var count = 0
    private var info = "Waiting for input"
    private var interval = 0f
    private val ranges = longArrayOf(0,0,0)
    private var frameSum = 0L
    private var peak = 0L
    private var frames = 0
    private val gaps = StringBuilder(1200)
    private val samples = StringBuilder(2500)
    private var sequence = 0L
    private val mint = Color.rgb(81,231,185)
    private val amber = Color.rgb(255,179,83)
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val a = e.actionMasked
        if (a == MotionEvent.ACTION_CANCEL || a == MotionEvent.ACTION_DOWN) {
            fingers.forEach { it.active = false }
            camera = -1
        }
        // A batched MOVE contains distinct earlier positions. Visit all pointers
        // at one timestamp before advancing to the next timestamp.
        for (h in 0..e.historySize) {
            val past = h < e.historySize
            val time = if (past) e.getHistoricalEventTime(h) else e.eventTime
            for (i in 0 until e.pointerCount) {
                val id = e.getPointerId(i)
                val f = fingers.getOrNull(id) ?: continue
                val x = if (past) e.getHistoricalX(i,h) else e.getX(i)
                val y = if (past) e.getHistoricalY(i,h) else e.getY(i)
                if (!past && i == e.actionIndex && (a == 0 || a == 5)) {
                    f.life = ++serial
                    f.active = true
                    f.trail.clear()
                    f.role=role(x,y)
                    // Only an unassigned initial tap can change the view.
                    // Moving through the badge or adding a finger cannot.
                    if (a == MotionEvent.ACTION_DOWN && f.role == -1 &&
                        x >= .475f*width && x <= .605f*width &&
                        y >= .038f*height && y <= .122f*height) {
                        showTouch = !showTouch
                    }
                    if (f.role in 2..3) {
                        val k = f.role
                        presses[k]++
                        badges[k] = "${labels[k]}    ${presses[k]}"
                        flashUntil[k] = android.os.SystemClock.uptimeMillis() + 250
                    }
                    if (camera == -1 && f.role==0) camera = id
                } else if (f.active) {
                    if (x != f.x || y != f.y) {
                        if (camera == id || (dragFire && f.role == 2)) {
                            touchTrail.add(f.x, f.y, x, y)
                            val x0 = dx
                            val y0 = dy
                            path.move(x - f.x, y - f.y)
                            cameraTrail.add(x0, y0, dx, dy)
                        } else {
                            f.trail.add(f.x, f.y, x, y)
                        }
                    }
                }
                f.x=x
                f.y=y
                if (!past && i==e.actionIndex && (a==1 || a==6)) {
                    f.active=false
                    if (camera==id) camera=-1
                }
                // One row per pointer. Only the action index starts or ends a lifetime.
                val phase = if (past || (i != e.actionIndex && (a == 5 || a == 6))) MotionEvent.ACTION_MOVE else a
                if (samples.isNotEmpty()) samples.append('|')
                samples.append(time).append(',').append(phase).append(',').append(id)
                    .append(',').append(f.life).append(',').append(x).append(',').append(y)
                    .append(',').append(e.historySize).append(',').append(dx).append(',').append(dy)
                    .append(',').append(if (past) 1 else 0).append(',').append(++sequence)
                if (samples.length >= 2400) flushSamples()
            }
        }
        flushSamples()
        count++
        return true
    }
    private fun flushSamples() {
        if (samples.isNotEmpty()) Log.i("StrideLab","samples,$samples")
        samples.setLength(0)
    }
    override fun onDraw(canvas: Canvas) {
        val now = drawingTime * 1_000_000L
        if(last!=0L) {
            val gap=now-last
            frameSum+=gap
            peak=maxOf(peak,gap)
            frames++
            gaps.append(',').append(gap / 1_000_000L)
            if(gap>25_000_000) ranges[0]++
            if(gap>50_000_000) ranges[1]++
            if(gap>100_000_000) ranges[2]++
            if(frameSum>=1_000_000_000) {
                interval=frameSum.toFloat()/frames/1e6f
                info="%.2f ms avg   %.2f ms peak   %d events".format(interval,peak/1e6,count)
                Log.i("StrideLab","frames,$now,$frames,$frameSum,$peak,${ranges.joinToString()},$count$gaps")
                gaps.setLength(0)
                frameSum=0; peak=0; frames=0; ranges.fill(0)
            }
        }
        last=now
        canvas.drawColor(Color.rgb(10,19,32))
        val w=width.toFloat()
        val h=height.toFloat()
        paint.style=Paint.Style.STROKE
        paint.strokeWidth=3f
        paint.color=Color.rgb(43,66,86)
        val cell=w/16
        // Translate a reference grid by observed touch displacement only.
        for(i in -1..17) {
            val x=i*cell+dx%cell
            val y=i*cell+dy%cell
            canvas.drawLine(x,0f,x,h,paint)
            canvas.drawLine(0f,y,w,y,paint)
        }
        path.follow(w, h, points[0], points[1])
        paint.strokeCap=Paint.Cap.ROUND
        paint.color=mint
        paint.strokeWidth=h*.003f
        if (showTouch) {
            touchTrail.draw(canvas,paint)
        } else {
            canvas.save()
            canvas.translate(path.offsetX, path.offsetY)
            cameraTrail.draw(canvas,paint)
            canvas.restore()
        }
        paint.style=Paint.Style.FILL
        paint.color=Color.rgb(19,35,49)
        canvas.drawRoundRect(.025f*w,.038f*h,.46f*w,.202f*h,h*.018f,h*.018f,paint)
        canvas.drawRoundRect(.475f*w,.038f*h,.605f*w,.122f*h,h*.018f,h*.018f,paint)
        paint.textAlign=Paint.Align.CENTER
        paint.color=if (showTouch) amber else mint
        paint.textSize=h*.025f
        canvas.drawText(if (showTouch) "TOUCH" else "CAMERA",.54f*w,.075f*h,paint)
        paint.color=Color.rgb(175,195,214)
        paint.textSize=h*.019f
        canvas.drawText("Tap to switch",.54f*w,.104f*h,paint)
        paint.textAlign=Paint.Align.LEFT
        paint.color=mint
        paint.textSize=h*.028f
        canvas.drawText(if (dragFire) "STRIDE    /    DRAG FIRE" else "STRIDE    /    INPUT LAB",.042f*w,.081f*h,paint)
        paint.color=Color.WHITE
        paint.textSize=h*.032f
        canvas.drawText("X  ${dx.toInt()}      Y  ${dy.toInt()}      •      ${fingers.count { it.active }} contacts",.042f*w,.129f*h,paint)
        paint.color=Color.rgb(175,195,214)
        paint.textSize=h*.023f
        canvas.drawText(info,.042f*w,.172f*h,paint)
        canvas.drawText("F2   Release cursor         F3   Labels         F8   Mark issue",.035f*w,.965f*h,paint)
        paint.textAlign=Paint.Align.CENTER
        for (k in 0..3) {
            val x=points[2*k]*w
            val y=points[2*k+1]*h
            val radius=h*(if (k==1) points[8] else .038f)
            val active=fingers.any { it.active && it.role==k }
            val flash = flashUntil[k] > drawingTime
            if (k >= 2) {
                val cx = (if (k == 2) .705f else .89f) * w
                paint.style=Paint.Style.FILL
                paint.color=if (active) mint else if (flash) amber else Color.rgb(19,35,49)
                canvas.drawRoundRect(cx-.085f*w,.038f*h,cx+.085f*w,.122f*h,h*.018f,h*.018f,paint)
                paint.color=if (active || flash) Color.rgb(10,19,32) else Color.WHITE
                paint.textSize=h*.031f
                canvas.drawText(badges[k],cx,.091f*h,paint)
                if (active && k == 3) {
                    paint.style=Paint.Style.STROKE
                    paint.color=mint
                    paint.strokeWidth=h*.003f
                    canvas.drawCircle(w/2,h/2,h*.104f,paint)
                    canvas.drawLine(w/2-h*.04f,h/2,w/2+h*.04f,h/2,paint)
                    canvas.drawLine(w/2,h/2-h*.04f,w/2,h/2+h*.04f,paint)
                }
            }
            paint.color=if (active) mint else if (flash) amber else Color.rgb(125,155,185)
            paint.style=Paint.Style.STROKE
            paint.strokeWidth=h*(if (active) .005f else .002f)
            canvas.drawCircle(x,y,radius,paint)
            paint.style=Paint.Style.FILL
            paint.textSize=h*.021f
            canvas.drawText(labels[k],x.coerceIn(.04f*w,.96f*w),if(y<radius+h*.06f)y+radius+h*.04f else y-radius-h*.018f,paint)
            if (active) canvas.drawCircle(x,y,h*.008f,paint)
        }
        paint.textAlign=Paint.Align.LEFT
        for((id,f) in fingers.withIndex()) if(f.active) {
            paint.color=if(id==camera) mint else amber
            paint.style=Paint.Style.STROKE
            paint.strokeWidth=h*.003f
            f.trail.draw(canvas,paint)
            paint.style=Paint.Style.FILL
            val tracked = (id == camera || (dragFire && f.role == 2 && camera == -1)) && !showTouch
            if (tracked) paint.color=mint
            val px = if (tracked) dx + path.offsetX else f.x
            val py = if (tracked) dy + path.offsetY else f.y
            canvas.drawCircle(px,py,h*.016f,paint)
            canvas.drawText(if (tracked) "CAMERA" else "#$id / ${f.life}",px+16,py-16,paint)
        }
        postInvalidateOnAnimation()
    }
}
