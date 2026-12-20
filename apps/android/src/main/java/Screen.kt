package dev.nes

import android.opengl.GLES20.*
import android.opengl.GLSurfaceView
import java.nio.ByteBuffer
import java.nio.ByteOrder
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10

class Screen : GLSurfaceView.Renderer {
    private val pixels = ByteBuffer.allocateDirect(256 * 240 * 4)
    private val vertices = ByteBuffer.allocateDirect(32).order(ByteOrder.nativeOrder())
        .asFloatBuffer().apply { put(floatArrayOf(-1f,-1f,1f,-1f,-1f,1f,1f,1f)); rewind() }

    @Synchronized fun publish(frame: ByteBuffer) {
        pixels.clear()
        pixels.put(frame)
        pixels.flip()
    }

    override fun onSurfaceCreated(gl: GL10, cfg: EGLConfig) {
        val program = glCreateProgram()
        fun attach(type: Int, source: String) {
            val shader = glCreateShader(type)
            glShaderSource(shader, source)
            glCompileShader(shader)
            glAttachShader(program, shader)
            glDeleteShader(shader)
        }
        attach(GL_VERTEX_SHADER, """
            attribute vec2 pos;
            varying vec2 uv;
            void main(){gl_Position=vec4(pos,0.,1.);uv=pos*vec2(.5,-.5)+.5;}
        """)
        attach(GL_FRAGMENT_SHADER, """
            precision mediump float;
            varying vec2 uv;
            uniform sampler2D tex;
            void main(){gl_FragColor=texture2D(tex,uv);}
        """)
        glBindAttribLocation(program, 0, "pos")
        glLinkProgram(program)
        glUseProgram(program)
        glEnableVertexAttribArray(0)
        glVertexAttribPointer(0, 2, GL_FLOAT, false, 0, vertices)
        val ids = IntArray(1)
        glGenTextures(1, ids, 0)
        glBindTexture(GL_TEXTURE_2D, ids[0])
        for (key in listOf(GL_TEXTURE_MIN_FILTER, GL_TEXTURE_MAG_FILTER))
            glTexParameteri(GL_TEXTURE_2D, key, GL_NEAREST)
        for (key in listOf(GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T))
            glTexParameteri(GL_TEXTURE_2D, key, GL_CLAMP_TO_EDGE)
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 256, 240, 0, GL_RGBA, GL_UNSIGNED_BYTE, null)
    }

    override fun onSurfaceChanged(gl: GL10, width: Int, height: Int) {
        val w = minOf(width, height * 16 / 15)
        val h = w * 15 / 16
        glViewport((width-w)/2, (height-h)/2, w, h)
    }

    @Synchronized override fun onDrawFrame(gl: GL10) {
        glClear(GL_COLOR_BUFFER_BIT)
        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, 256, 240, GL_RGBA, GL_UNSIGNED_BYTE, pixels)
        glDrawArrays(GL_TRIANGLE_STRIP, 0, 4)
    }
}
