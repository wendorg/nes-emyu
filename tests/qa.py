import csv
import subprocess
import sys
from hashlib import sha256
from pathlib import Path

base = Path("fixtures/scale.nes")
header = "frame,pad0,pad1,rgba_sha256,pcm_sha256".split(",")


def rom():
    code = bytearray([0x78, 0xd8])  # SEI, CLD
    emit = code.extend

    def write(addr, value):
        emit([0xa9, value, 0x8d, addr & 255, addr >> 8])

    def wait_blank():
        emit([0x2c, 2, 0x20, 0x10, 0xfb])  # BIT PPUSTATUS / BPL

    wait_blank()
    wait_blank()
    write(0x2006, 0x3f)
    write(0x2006, 0)
    for color in [15, 1] + [15] * 15 + [0x27]:
        write(0x2007, color)
    write(0x2006, 0)
    write(0x2006, 0)
    write(0, 64)  # x
    write(1, 0)   # note
    write(0x4015, 1)
    write(0x4000, 0xbf)
    write(0x2001, 0x1e)
    loop = len(code)
    wait_blank()
    write(0x4016, 1)
    write(0x4016, 0)
    # A on port 0 moves right, B on port 1 moves left.
    emit([0xad, 0x16, 0x40, 0x4a, 0x90, 2, 0xe6, 0])
    emit([0xad, 0x17, 0x40, 0xad, 0x17, 0x40, 0x4a, 0x90, 2, 0xc6, 0])
    write(0x2003, 0)
    for v in [95, 1, 0]:
        write(0x2004, v)
    emit([0xa5, 0, 0x8d, 4, 0x20])
    # Pulse 1, C5 through C6, 32 frames per note.
    emit([0xa5, 1] + [0x4a] * 5 + [0xaa, 0xbd, 0, 0x82, 0x8d, 2, 0x40])
    write(0x4003, 0xf8)
    emit([0xe6, 1, 0x4c, loop & 255, 0x80 + (loop >> 8)])
    prg = bytearray(16384)
    prg[:len(code)] = code
    prg[512:520] = bytes([213, 189, 169, 159, 142, 126, 112, 106])
    prg[-6:] = bytes([0, 128] * 3)
    tiles = bytearray(8192)
    tiles[:8] = bytes([170, 85] * 4)
    tiles[16:24] = bytes([60, 126, 255, 255, 255, 255, 126, 60])
    return b"NES\x1a\x01\x01" + bytes(10) + prg + tiles


def digest(data):
    return sha256(data).hexdigest()


def compare(path, expected):
    with path.open(newline="") as stream:
        rows = list(csv.reader(stream))
    if len(rows) != len(expected):
        sys.exit(f"{path}: {len(rows)} rows, expected {len(expected)}")
    for i, (actual, wanted) in enumerate(zip(rows, expected)):
        if actual != wanted:
            sys.exit(f"{path} frame {i}: {actual} expected {wanted}")


def main():
    generate = sys.argv[1:] == ["--generate"]
    checksum = base.with_suffix(".sha256")
    golden = base.with_suffix(".csv")
    signature = digest(rom()) + "\n"
    if generate:
        base.write_bytes(rom())
        checksum.write_text(signature)
    if base.read_bytes() != rom() or checksum.read_text() != signature:
        sys.exit("ROM mismatch")
    pads = [(int(i % 160 < 80), 2 * int(i % 160 >= 80)) for i in range(600)]
    Path("target/pads.bin").write_bytes(bytes(v for pair in pads for v in pair))
    rows = [header]
    x = 64
    with subprocess.Popen(["target/reference"], stdout=subprocess.PIPE) as proc:
        stream = proc.stdout
        for frame, (a, b) in enumerate(pads, 1):
            rgba = stream.read(245760)
            count = int.from_bytes(stream.read(4), "little")
            pcm = stream.read(count * 2)
            if len(rgba) != 245760 or not 700 <= count <= 800 or len(pcm) != count * 2:
                sys.exit(f"invalid output size at {frame}")
            if any(pcm) != (frame >= 4):
                sys.exit(f"unexpected audio at {frame}")
            if frame >= 4:
                x += a - b // 2
                line = rgba[99 * 1024:100 * 1024]
                gold = bytes.fromhex("d48820ff")
                if line.find(gold) != x * 4 or line.count(gold) != 8:
                    sys.exit(f"sprite at frame {frame}: expected {x}, got {line.find(gold)//4}")
                if rgba[:8] != bytes.fromhex("001e74ff000000ff"):
                    sys.exit(f"background at frame {frame}: {rgba[:8].hex()}")
            rows.append([str(frame), str(a), str(b), digest(rgba), digest(pcm)])
        if stream.read(1) or proc.wait():
            sys.exit("reference failed")
    if generate:
        with golden.open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(rows)
    compare(golden, rows)
    for path in [] if generate else sys.argv[1:]:
        compare(Path(path), rows)
    print("T7 OK (600 frames)")


if __name__ == "__main__":
    main()
