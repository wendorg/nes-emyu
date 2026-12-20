import UIKit
import MetalKit
import AVFoundation
import UniformTypeIdentifiers

@main
final class App: UIResponder, UIApplicationDelegate {
    var window: UIWindow?
    let player = Player()
    func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        window = UIWindow(frame: UIScreen.main.bounds)
        window?.rootViewController = player
        window?.makeKeyAndVisible()
        return true
    }
    func applicationWillResignActive(_ application: UIApplication) { player.pause() }
    func applicationWillTerminate(_ application: UIApplication) { player.close() }
}

final class Player: UIViewController, UIDocumentPickerDelegate {
    private var console: Console?
    private var rom: Data?
    private var sound: Sound?
    private var timer: Timer?
    private var next = 0.0
    private var readingCSV = false
    private let display = Display(frame: .zero, device: MTLCreateSystemDefaultDevice())
    private let pad = Pad()
    private let status = UILabel()
    private let controls = UIStackView()

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        display.isPaused = true
        display.autoResizeDrawable = false
        display.drawableSize = CGSize(width: 256, height: 240)
        display.framebufferOnly = false
        display.layer.magnificationFilter = .nearest
        pad.isMultipleTouchEnabled = true
        pad.contentMode = .redraw
        status.textColor = .white
        status.adjustsFontSizeToFitWidth = true
        status.text = "Open a .nes file"
        controls.distribution = .fillEqually
        for title in ["Files","Play","Silent","Pause","Reset","T7"] {
            let button = UIButton(type: .system)
            button.setTitle(title, for: .normal)
            button.addAction(UIAction { [weak self] _ in self?.action(title) }, for: .touchUpInside)
            controls.addArrangedSubview(button)
        }
        for item in [display as UIView, status, controls, pad] { view.addSubview(item) }
        NotificationCenter.default.addObserver(self, selector: #selector(interruption(_:)),
            name: AVAudioSession.interruptionNotification, object: nil)
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        let area = view.safeAreaLayoutGuide.layoutFrame
        let w = min(area.width, area.height * 0.56 * 256 / 240)
        display.frame = CGRect(x: area.midX-w/2, y: area.minY, width: w, height: w*240/256)
        status.frame = CGRect(x: area.minX, y: display.frame.maxY, width: area.width, height: 28)
        controls.frame = status.frame.offsetBy(dx: 0, dy: 28)
        controls.frame.size.height = 44
        let h = min(190, max(0, area.maxY-controls.frame.maxY))
        pad.frame = CGRect(x: area.minX, y: area.maxY-h, width: area.width, height: h)
    }

    @objc private func interruption(_ note: Notification) {
        if note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt == AVAudioSession.InterruptionType.began.rawValue {
            pause()
        }
    }

    func close() { pause(); console = nil; rom = nil }
    func pause() {
        timer?.invalidate()
        timer = nil
        sound?.stop()
        sound = nil
        pad.clear()
        pad.setNeedsDisplay()
        if let console { status.text = "Paused at frame \(console.frame)" }
    }

    private func action(_ title: String) {
        pause()
        do {
            switch title {
            case "Files", "T7":
                readingCSV = title == "T7"
                if readingCSV && rom == nil { return }
                let picker = UIDocumentPickerViewController(forOpeningContentTypes: readingCSV ? [.commaSeparatedText] : [.data])
                picker.delegate = self
                present(picker, animated: true)
            case "Reset":
                try console?.reset()
                status.text = "Reset · Play to resume"
            case "Play", "Silent":
                guard console != nil, UIApplication.shared.applicationState == .active else { return }
                if title == "Play" { sound = Sound() }
                next = CACurrentMediaTime()
                try fill()
                try sound?.start()
                status.text = title
                let pulse = Timer(timeInterval: 0.005, repeats: true) { [weak self] _ in
                    do { try self?.fill() } catch { self?.fail(error) }
                }
                timer = pulse
                RunLoop.main.add(pulse, forMode: .common)
            default: break
            }
        } catch { fail(error) }
    }

    private func fail(_ error: Error) {
        pause()
        if let failure = error as? Failure, failure.message == "NES error 8" { close() }
        status.text = error.localizedDescription
    }

    private func fill() throws {
        guard let console else { return }
        let now = CACurrentMediaTime()
        let previous = console.frame
        for _ in 0..<3 {
            guard sound?.needsFrame ?? (now >= next) else { break }
            try console.step(pad.mask)
            sound?.enqueue(console)
            next += Double(console.count) / 48000
        }
        if console.frame != previous { display.show(console.pixels) }
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let url = urls.first else { return }
        do {
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            let file = try FileHandle(forReadingFrom: url)
            defer { try? file.close() }
            let data = try file.read(upToCount: readingCSV ? 200000 : 65553) ?? Data()
            if readingCSV, let rom {
                let csv = try replay(rom, String(decoding: data, as: UTF8.self))
                let result = FileManager.default.temporaryDirectory.appendingPathComponent("ios.csv")
                try csv.write(to: result, atomically: true, encoding: .utf8)
                present(UIDocumentPickerViewController(forExporting: [result], asCopy: true), animated: true)
            } else {
                console = try Console(data)
                self.rom = data
                status.text = "Ready · Play to start"
            }
        } catch { status.text = error.localizedDescription }
    }
}
