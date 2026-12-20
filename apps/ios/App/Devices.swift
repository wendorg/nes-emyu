import UIKit
import MetalKit
import AVFoundation

final class Sound {
    private let engine = AVAudioEngine()
    private let lock = NSLock()
    private var ring = [Float](repeating: 0, count: 3840)
    private var head = 0
    private var used = 0
    private(set) var underruns = 0

    init() {
        let format = AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 1)!
        let source = AVAudioSourceNode(format: format) { [weak self] _, _, frames, list in
            let buffer = UnsafeMutableAudioBufferListPointer(list)[0]
            let out = buffer.mData!.assumingMemoryBound(to: Float.self)
            out.update(repeating: 0, count: Int(frames))
            guard let self, self.lock.try() else { return noErr }
            defer { self.lock.unlock() }
            let take = min(Int(frames), self.used)
            if take < frames { self.underruns += 1 }
            for i in 0..<take {
                out[i] = self.ring[self.head]
                self.head = (self.head + 1) % 3840
            }
            self.used -= take
            return noErr
        }
        engine.attach(source)
        engine.connect(source, to: engine.mainMixerNode, format: format)
    }

    var needsFrame: Bool {
        lock.lock()
        defer { lock.unlock() }
        return used < 1920
    }

    func enqueue(_ console: Console) {
        lock.lock()
        defer { lock.unlock() }
        for sample in console.samples.prefix(console.count) {
            ring[(head + used) % 3840] = Float(sample) / 32768
            used += 1
        }
    }

    func start() throws {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playback)
        try session.setActive(true)
        try engine.start()
    }

    func stop() {
        engine.stop()
        try? AVAudioSession.sharedInstance().setActive(false)
        NSLog("Audio underruns %d", underruns)
    }
}

final class Display: MTKView {
    private lazy var queue = device?.makeCommandQueue()
    private var frameImage: CIImage?
    private lazy var context = CIContext(mtlDevice: device!)

    func show(_ pixels: [UInt8]) {
        frameImage = CIImage(bitmapData: Data(pixels), bytesPerRow: 1024,
                             size: CGSize(width: 256, height: 240), format: .RGBA8,
                             colorSpace: CGColorSpaceCreateDeviceRGB())
        draw()
    }

    override func draw(_ rect: CGRect) {
        guard let frameImage, let drawable = currentDrawable,
              let command = queue?.makeCommandBuffer() else { return }
        context.render(frameImage, to: drawable.texture, commandBuffer: command,
                       bounds: frameImage.extent, colorSpace: CGColorSpaceCreateDeviceRGB())
        command.present(drawable)
        command.commit()
    }
}

final class Pad: UIView {
    private var masks = [ObjectIdentifier: UInt8]()
    var mask: UInt8 { masks.values.reduce(0, |) }
    func clear() { masks.removeAll() }
    private let cells = [80,16,144,0,0,0,0, 64,0,128,0,2,0,1, 96,32,160,4,0,8,0]
    private let titles = ["↖","↑","↗","","","","", "←","","→","","B","","A", "↙","↓","↘","Select","","Start",""]
    private func cell(_ i: Int) -> CGRect {
        let w = bounds.width / 7, h = bounds.height / 3
        return CGRect(x: CGFloat(i%7)*w, y: CGFloat(i/7)*h, width: w, height: h)
    }
    override func draw(_ rect: CGRect) {
        for i in cells.indices where cells[i] != 0 {
            let box = cell(i).insetBy(dx: 2, dy: 2)
            let bit = UInt8(cells[i])
            (mask & bit == bit ? UIColor.systemBlue : UIColor.darkGray).setFill()
            UIBezierPath(roundedRect: box, cornerRadius: 9).fill()
            let style = NSMutableParagraphStyle()
            style.alignment = .center
            (titles[i] as NSString).draw(in: CGRect(x: box.minX,y: box.midY-9,width: box.width,height: 20),
                withAttributes: [.foregroundColor: UIColor.white, .font: UIFont.boldSystemFont(ofSize: 13), .paragraphStyle: style])
        }
    }
    private func update(_ touches: Set<UITouch>, ended: Bool = false) {
        for touch in touches {
            let id = ObjectIdentifier(touch)
            if ended { masks[id] = nil }
            else if touch.phase == .began || masks[id] != nil {
                let point = touch.location(in: self)
                masks[id] = cells.indices.first { cell($0).contains(point) }.map { UInt8(cells[$0]) } ?? 0
            }
        }
        setNeedsDisplay()
    }
    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) { update(touches) }
    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) { update(touches) }
    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) { update(touches, ended: true) }
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) { update(touches, ended: true) }
}
