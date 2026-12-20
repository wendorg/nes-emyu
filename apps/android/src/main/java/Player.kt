package dev.nes

import android.app.Activity
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.graphics.*
import android.media.*
import android.opengl.GLSurfaceView
import android.os.*
import android.view.*
import android.widget.*
import java.util.concurrent.Executors

class Player : Activity() {
    private val worker = Executors.newSingleThreadExecutor()
    private val screen = Screen()
    private lateinit var display: GLSurfaceView
    private lateinit var pad: Pad
    private lateinit var resume: Button
    private val manager by lazy { getSystemService(AudioManager::class.java)!! }
    private val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_GAME).build()
    private val focus by lazy {
        AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(attributes)
            .setOnAudioFocusChangeListener { if (it < 0) halt() }.build()
    }
    private var active = false
    private var session: Session? = null // worker only
    @Volatile private var playing = false
    @Volatile private var mask = 0

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            fitsSystemWindows = true
            setOnApplyWindowInsetsListener { view, insets ->
                view.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop,
                    insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
                insets
            }
        }
        val bar = LinearLayout(this)
        bar.addView(Button(this).apply {
            text = "ROM を選択"
            setOnClickListener {
                halt()
                startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), 1)
            }
        })
        resume = Button(this).apply {
            text = "再開"
            isEnabled = false
            setOnClickListener { if (playing) halt() else startGame() }
        }
        bar.addView(resume)
        root.addView(bar)
        display = GLSurfaceView(this).apply {
            setEGLContextClientVersion(2)
            setRenderer(screen)
            renderMode = GLSurfaceView.RENDERMODE_WHEN_DIRTY
        }
        root.addView(display, LinearLayout.LayoutParams(-1, 0, 1f))
        pad = Pad()
        root.addView(pad, -1, (132 * resources.displayMetrics.density).toInt())
        setContentView(root)
        if ((applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0 &&
            intent.getBooleanExtra("t7", false)) worker.execute {
            runCatching { replay(filesDir) }.fold({ message("T7 OK") }, { message(it.toString()) })
        }
    }

    private fun message(s: String) = runOnUiThread { Toast.makeText(this, s, Toast.LENGTH_LONG).show() }

    override fun onActivityResult(request: Int, code: Int, data: Intent?) {
        super.onActivityResult(request, code, data)
        val uri = data?.data ?: return
        if (request != 1 || code != RESULT_OK) return
        worker.execute {
            try {
                val bytes = ByteArray(65553)
                var n = 0
                requireNotNull(contentResolver.openInputStream(uri)).use { stream ->
                    while (n < bytes.size) {
                        val count = stream.read(bytes, n, bytes.size - n)
                        if (count < 0) break
                        n += count
                    }
                }
                require(n < bytes.size) { "長さ超過" }
                val next = Session(bytes.copyOf(n))
                session?.close()
                session = next
                runOnUiThread { resume.isEnabled = true }
            } catch (e: Exception) { message(e.message ?: "読み込み失敗") }
        }
    }

    private fun startGame() {
        if (!active || playing) return
        if (manager.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            message("音声を使用できません")
            return
        }
        playing = true
        resume.text = "停止"
        worker.execute {
            try { play(requireNotNull(session)) }
            catch (e: Exception) { runOnUiThread { halt(); message(e.toString()) } }
        }
    }

    private fun play(machine: Session) {
        val format = AudioFormat.Builder().setSampleRate(48000)
            .setEncoding(AudioFormat.ENCODING_PCM_16BIT).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build()
        val track = AudioTrack.Builder().setAudioAttributes(attributes).setAudioFormat(format)
            .setBufferSizeInBytes(7680).build()
        try {
            var written = 0L
            var started = false
            while (playing) {
                val queued = written - (track.playbackHeadPosition.toLong() and 0xffffffffL)
                if (queued >= 1920) {
                    if (!started) { track.play(); started = true }
                    Thread.sleep(2)
                    continue
                }
                machine.step(mask)
                screen.publish(machine.video)
                display.requestRender()
                while (playing && machine.audio.hasRemaining()) {
                    val count = track.write(machine.audio, machine.audio.remaining(), AudioTrack.WRITE_NON_BLOCKING)
                    check(count >= 0)
                    written += count / 2
                    if (count == 0) Thread.sleep(1)
                }
            }
        } finally {
            track.pause()
            track.flush()
            android.util.Log.d("NES", "underruns=${track.underrunCount}")
            track.release()
        }
    }

    private fun halt() {
        mask = 0
        pad.clear()
        if (!playing) return
        playing = false
        worker.submit {}.get()
        manager.abandonAudioFocusRequest(focus)
        resume.text = "再開"
    }

    override fun onPause() {
        active = false
        halt()
        display.onPause()
        super.onPause()
    }
    override fun onResume() {
        super.onResume()
        active = true
        display.onResume()
    }
    override fun onDestroy() {
        worker.execute { session?.close() }
        worker.shutdown()
        super.onDestroy()
    }

    inner class Pad : View(this@Player) {
        private val contacts = mutableMapOf<Int, Int>()
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
        private val keys = listOf("A","B","Select","Start","↑","↓","←","→")
        private val centers = listOf(.9f to .4f,.76f to .6f,.43f to .5f,.59f to .5f,
            .19f to .18f,.19f to .82f,.07f to .5f,.31f to .5f)
        private fun box(i: Int): RectF {
            val (x,y) = centers[i]
            val dx = if (i in 2..3) .078f else if (i < 2) .07f else .06f
            val dy = if (i < 4) .22f else .16f
            return RectF((x-dx)*width,(y-dy)*height,(x+dx)*width,(y+dy)*height)
        }
        override fun onDraw(canvas: Canvas) {
            paint.textSize = minOf(width*.042f, height*.15f)
            for (i in keys.indices) {
                val r = box(i)
                paint.color = if (mask and (1 shl i) != 0) Color.BLUE else Color.DKGRAY
                canvas.drawRoundRect(r, 14f, 14f, paint)
                paint.color = Color.WHITE
                canvas.drawText(keys[i], r.centerX(), r.centerY()+paint.textSize*.35f, paint)
            }
        }
        fun clear() { contacts.clear(); mask = 0; invalidate() }
        override fun onTouchEvent(e: MotionEvent): Boolean {
            if (!playing || e.actionMasked == MotionEvent.ACTION_CANCEL || e.actionMasked == MotionEvent.ACTION_UP) { clear(); return true }
            contacts.clear()
            for (j in 0 until e.pointerCount) {
                if (e.actionMasked == MotionEvent.ACTION_POINTER_UP && j == e.actionIndex) continue
                val i = keys.indices.firstOrNull { box(it).contains(e.getX(j), e.getY(j)) } ?: continue
                contacts[e.getPointerId(j)] = 1 shl i
            }
            mask = contacts.values.fold(0, Int::or)
            invalidate()
            return true
        }
    }
}
