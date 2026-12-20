class Output extends AudioWorkletProcessor {
  constructor() {
    super()
    this.ring = new Float32Array(3840)
    this.head = this.size = this.phase = this.used = this.misses = 0
    this.port.onmessage = ({data}) => {
      if (!data) { this.closed = true; this.size = 0; return }
      for (const value of data) {
        if (this.size === this.ring.length) break
        this.ring[(this.head + this.size++) % this.ring.length] = value / 32768
      }
      if (this.size >= 1920) this.started = true
    }
  }
  process(_, outputs) {
    if (this.closed) return false
    if (!this.started) return true
    const out = outputs[0][0]
    for (let i = 0; i < out.length; i++) {
      if (!this.size) { this.misses++; break }
      out[i] = this.ring[this.head]
      this.phase += 48000
      while (this.phase >= sampleRate) {
        this.phase -= sampleRate
        if (this.size) {
          this.head = (this.head + 1) % this.ring.length
          this.size--
          this.used++
        }
      }
    }
    if (this.used >= 256) {
      this.port.postMessage({used:this.used, misses:this.misses})
      this.used = 0
    }
    return true
  }
}
registerProcessor('pcm', Output)
