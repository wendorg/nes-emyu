use nes_core::Machine;
use std::io::{self, Write};

fn main() {
    let mut machine = Machine::load(&std::fs::read("fixtures/scale.nes").unwrap()).unwrap();
    let mut out = io::stdout().lock();
    let pads = std::fs::read("target/pads.bin").unwrap();
    assert_eq!(pads.len(), 1200);
    for (i, pair) in pads.chunks_exact(2).enumerate() {
        for port in 0..2 {
            machine.set_pad(port, pair[port as usize]).unwrap();
        }
        assert_eq!(machine.run_frame().unwrap(), i as u64 + 1);
        assert_eq!(machine.rgba().len(), 256 * 240 * 4);
        out.write_all(machine.rgba()).unwrap();
        out.write_all(&(machine.pcm().len() as u32).to_le_bytes()).unwrap();
        for sample in machine.pcm() {
            out.write_all(&sample.to_le_bytes()).unwrap();
        }
    }
}
