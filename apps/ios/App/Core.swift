import Foundation
import CryptoKit
import NesCore

struct Failure: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

final class Console {
    private let handle: OpaquePointer
    private(set) var pixels = [UInt8](repeating: 0, count: 245760)
    private(set) var samples = [Int16](repeating: 0, count: 1024)
    private(set) var count = 0
    private(set) var frame: UInt64 = 0

    init(_ data: Data) throws {
        guard data.count <= 65552 else { throw Failure(message: "ROM too large") }
        var result: OpaquePointer?
        let code = data.withUnsafeBytes {
            nes_load($0.bindMemory(to: UInt8.self).baseAddress, UInt32(data.count), &result)
        }
        guard code == 0, let result else {
            let reasons: [Int32: String] = [1: "Invalid header", 2: "Unsupported ROM", 3: "Invalid length"]
            throw Failure(message: reasons[code] ?? "ROM error \(code)")
        }
        handle = result
    }

    deinit { nes_destroy(handle) }

    private func check(_ code: Int32) throws {
        guard code == 0 else { throw Failure(message: "NES error \(code)") }
    }

    func reset() throws { try check(nes_reset(handle)) }

    func step(_ first: UInt8, _ second: UInt8 = 0) throws {
        try check(nes_set_pad(handle, 0, first))
        try check(nes_set_pad(handle, 1, second))
        var pc: UInt16 = 0
        var op: UInt8 = 0
        let code = nes_run_frame(handle, &frame, &pc, &op)
        if code == 5 { throw Failure(message: String(format: "PC %04X opcode %02X", pc, op)) }
        try check(code)
        var n: UInt32 = 0
        try check(nes_copy_rgba(handle, &pixels, 245760, &n))
        try check(nes_copy_pcm(handle, &samples, 1024, &n))
        count = Int(n)
    }
}

func replay(_ rom: Data, _ csv: String) throws -> String {
    func digest(_ data: Data) -> String {
        SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
    }
    let machine = try Console(rom)
    let lines = csv.split(whereSeparator: \.isNewline)
    let header = "frame,pad0,pad1,rgba_sha256,pcm_sha256"
    guard lines.count == 601, lines[0] == header else { throw Failure(message: "Expected T7 CSV") }
    var output = header + "\n"
    for (index, line) in lines.dropFirst().enumerated() {
        let row = line.split(separator: ",", omittingEmptySubsequences: false)
        guard row.count == 5, Int(row[0]) == index + 1,
              let a = UInt8(row[1]), let b = UInt8(row[2]) else {
            throw Failure(message: "Invalid input frame \(index + 1)")
        }
        try machine.step(a, b)
        let pcm = machine.samples.prefix(machine.count).map(\.littleEndian)
        let audio = pcm.withUnsafeBytes { digest(Data($0)) }
        output += "\(machine.frame),\(a),\(b),\(digest(Data(machine.pixels))),\(audio)\n"
    }
    return output
}
