package dev.nes

import java.io.File
import java.nio.ByteBuffer
import java.security.MessageDigest

object Core {
    init { System.loadLibrary("nes_android") }
    @JvmStatic external fun load(bytes: ByteArray): Long
    @JvmStatic external fun frame(handle: Long, a: Int, b: Int, video: ByteBuffer, audio: ByteBuffer): Int
    @JvmStatic external fun free(handle: Long)
}

class Session(bytes: ByteArray) : AutoCloseable {
    private var handle = Core.load(bytes)
    val video = ByteBuffer.allocateDirect(256 * 240 * 4)
    val audio = ByteBuffer.allocateDirect(4096)
    init {
        require(handle > 0) {
            when (handle) {
                -1L -> "ヘッダー破損"
                -2L -> "非対応形式"
                -3L -> "長さ不一致"
                else -> "JNI error"
            }
        }
    }
    fun step(a: Int, b: Int = 0) {
        video.clear()
        audio.clear()
        val n = Core.frame(handle, a, b, video, audio)
        check(n >= 0) {
            if (n <= -0x1000000) "PC=%04X opcode=%02X".format((-n shr 8) and 65535, -n and 255)
            else "JNI error $n"
        }
        audio.limit(n)
    }
    override fun close() {
        Core.free(handle)
        handle = 0
    }
}

fun replay(dir: File) {
    val md = MessageDigest.getInstance("SHA-256")
    fun hash(buf: ByteBuffer): String {
        md.update(buf)
        return md.digest().joinToString("") { "%02x".format(it) }
    }
    val input = File(dir, "input.csv").readLines()
    require(input.size == 601)
    Session(File(dir, "input.nes").readBytes()).use { machine ->
        File(dir, "output.csv").bufferedWriter().use { out ->
            out.write("frame,pad0,pad1,rgba_sha256,pcm_sha256\n")
            for (i in 1..600) {
                val (frame, a, b) = input[i].split(',')
                require(frame.toInt() == i)
                machine.step(a.toInt(), b.toInt())
                out.write("$i,$a,$b,${hash(machine.video)},${hash(machine.audio)}\n")
            }
        }
    }
}
