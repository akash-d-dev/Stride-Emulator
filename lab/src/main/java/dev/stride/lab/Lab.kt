package dev.stride.lab

import android.app.Activity
import android.graphics.*
import android.os.Bundle
import android.view.*
import android.util.Log

class Lab : Activity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = 5894
        setContentView(Surface(this))
    }
}

private class Finger {
    val trail = Path()
    var x = 0f
    var y = 0f
    var life = 0
    var active = false
    var steps = 0
}
private class Surface(activity: Activity) : View(activity) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val fingers = Array(32) { Finger() }
    private var serial = 0
    private var camera = -1
    private var dx = 0f
    private var dy = 0f
    private var last = 0L
    private var count = 0
    private var info = "Waiting for input"
    private var interval = 0f
    private val ranges = longArrayOf(0,0,0)
    private var frameSum = 0L
    private var peak = 0L
    private var frames = 0
    private val gaps = StringBuilder(1200)
    private val mint = Color.rgb(81,231,185)
    private val amber = Color.rgb(255,179,83)
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val a = e.actionMasked
        if (a == MotionEvent.ACTION_CANCEL || a == MotionEvent.ACTION_DOWN) {
            fingers.forEach { it.active = false }
            camera = -1
        }
        for (i in 0 until e.pointerCount) {
            val id = e.getPointerId(i)
            val f = fingers.getOrNull(id) ?: continue
            val x = e.getX(i)
            val y = e.getY(i)
            if (i == e.actionIndex && (a == 0 || a == 5)) {
                f.life = ++serial
                f.active = true
                f.trail.reset()
                f.trail.moveTo(x,y)
                // Only a down in the center box owns camera displacement.
                if (camera == -1 && x/width in .4f.. .7f && y/height in .35f.. .65f) camera = id
            } else if (f.active) {
                if (camera == id) { dx += x-f.x; dy += y-f.y }
                if (x != f.x || y != f.y) {
                    if (++f.steps % 1024 == 0) {
                        f.trail.reset()
                        f.trail.moveTo(f.x,f.y)
                    }
                    f.trail.lineTo(x,y)
                }
            }
            f.x=x
            f.y=y
            if (i==e.actionIndex && (a==1 || a==6)) {
                f.active=false
                if (camera==id) camera=-1
            }
            // One row per pointer. Only the action index starts or ends a lifetime.
            val phase = if (i != e.actionIndex && (a == 5 || a == 6)) MotionEvent.ACTION_MOVE else a
            Log.i("StrideLab","touch,${e.eventTime},$phase,$id,${f.life},$x,$y,${e.historySize},$dx,$dy")
        }
        count++
        return true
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
        for(i in 1..15) canvas.drawLine(w*i/16,0f,w*i/16,h,paint)
        for(i in 1..8) canvas.drawLine(0f,h*i/9,w,h*i/9,paint)
        paint.color=mint
        canvas.drawRect(.4f*w,.35f*h,.7f*w,.65f*h,paint)
        paint.style=Paint.Style.FILL
        paint.textSize=h*.037f
        canvas.drawText("STRIDE    /    INPUT LAB",.035f*w,.075f*h,paint)
        paint.color=Color.WHITE
        canvas.drawText(info,.035f*w,.14f*h,paint)
        canvas.drawText("Camera   X ${dx.toInt()}    Y ${dy.toInt()}    •    ${fingers.count { it.active }} contacts",.035f*w,.21f*h,paint)
        canvas.drawText("Touch inside the box to start a camera gesture",.035f*w,.94f*h,paint)
        for((id,f) in fingers.withIndex()) if(f.active) {
            paint.color=if(id==camera) mint else amber
            paint.style=Paint.Style.STROKE
            canvas.drawPath(f.trail,paint)
            paint.style=Paint.Style.FILL
            canvas.drawCircle(f.x,f.y,h*.016f,paint)
            canvas.drawText("#$id / ${f.life}",f.x+16,f.y-16,paint)
        }
        postInvalidateOnAnimation()
    }
}
