import dev.nes.*
fun main() {
 val dir = java.io.File("build")
 Session(java.io.File(dir,"input.nes").readBytes()).use {
    it.step(129)
    check(runCatching { Session(byteArrayOf()) }.isFailure)
    it.step(0)
 }
 replay(dir)
}
