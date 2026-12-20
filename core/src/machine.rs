pub const RGBA_LEN: usize = 256 * 240 * 4;
pub const SAMPLE_RATE: u32 = 48000;
#[derive(Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum LoadError {
    Header = 1,
    Unsupported = 2,
    Length = 3,
}
#[derive(Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum PadError {
    InvalidPort = 4,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Fault {
    pub pc: u16,
    pub opcode: u8,
}

use crate::{
    apu::Apu,
    bus::{Bus, Devices},
    cart::{Cartridge, Mirroring},
    cpu::Cpu,
    pads::Pads,
    ppu::Ppu,
    Lines, Phase,
};

struct Board {
    cart: Cartridge,
    ppu: Ppu,
    apu: Apu,
    pads: Pads,
    // PPUCTRL writes can raise NMI while the CPU borrows the interrupt lines.
    edges: Lines,
}
impl Devices for Board {
    fn read(&mut self, a: u16) -> u8 {
        match a {
            0x2000..=0x2007 => self.ppu.read(a, self.cart.chr()),
            0x4015 => self.apu.read_status(),
            0x4016 | 0x4017 => self.pads.read((a & 1) as usize),
            0x8000..=0xffff => self.cart.cpu_read(a),
            _ => unreachable!(),
        }
    }
    fn write(&mut self, a: u16, v: u8) {
        match a {
            0x2000..=0x2007 => self.ppu.write(a, v, &mut self.edges),
            0x4016 => self.pads.write(v),
            0x8000..=0xffff => {
                self.cart.write(a, v);
                self.ppu
                    .set_vertical(self.cart.mirroring() == Mirroring::Vertical)
            }
            _ => self.apu.write(a, v),
        }
    }
}
pub struct Machine {
    cpu: Cpu,
    bus: Bus,
    board: Board,
    lines: Lines,
    cycle: u64,
    phase: Phase,
    frame: u64,
    samples: Vec<i16>,
    fault: Option<Fault>,
}
impl Machine {
    pub fn load(bytes: &[u8]) -> Result<Self, LoadError> {
        let cart = Cartridge::load(bytes)?;
        let ppu = Ppu::new(cart.mirroring() == Mirroring::Vertical);
        Ok(Self {
            cpu: Cpu::default(),
            bus: Bus::default(),
            board: Board {
                cart,
                ppu,
                apu: Apu::new(),
                pads: Pads::default(),
                edges: Lines::default(),
            },
            lines: Lines::default(),
            cycle: 0,
            phase: Phase::Bus,
            frame: 0,
            samples: Vec::with_capacity(800),
            fault: None,
        })
    }
    pub fn reset(&mut self) {
        self.cpu.reset();
        self.bus.reset();
        self.board.ppu.reset();
        self.board.apu.reset();
        self.board.edges = Lines::default();
        self.lines = Lines::default();
        self.cycle = 0;
        self.phase = Phase::Bus;
        self.samples.clear();
        self.fault = None;
    }
    pub fn set_pad(&mut self, port: u8, mask: u8) -> Result<(), PadError> {
        self.board.pads.set_pad(port, mask)
    }
    fn step(&mut self) -> Result<bool, Fault> {
        match self.phase {
            Phase::Bus => {
                self.bus
                    .tick(&mut self.cpu, &mut self.lines, self.cycle, &mut self.board)?;
                self.lines.nmi_pending |= std::mem::take(&mut self.board.edges.nmi_pending);
                self.phase = Phase::Apu;
            }
            Phase::Apu => {
                if let Some(s) = self.board.apu.tick() {
                    self.samples.push(s)
                }
                self.lines.irq_level = self.board.apu.irq() || self.board.cart.irq();
                self.phase = Phase::Ppu0;
            }
            phase => {
                self.phase = match phase {
                    Phase::Ppu0 => Phase::Ppu1,
                    Phase::Ppu1 => Phase::Ppu2,
                    Phase::Ppu2 => {
                        self.cycle += 1;
                        Phase::Bus
                    }
                    _ => unreachable!(),
                };
                if self.board.ppu.mapper_clock() {
                    self.board.cart.scanline()
                }
                return Ok(self.board.ppu.tick(self.board.cart.chr(), &mut self.lines));
            }
        }
        Ok(false)
    }
    pub fn run_frame(&mut self) -> Result<u64, Fault> {
        if let Some(f) = &self.fault {
            return Err(Fault {
                pc: f.pc,
                opcode: f.opcode,
            });
        }
        self.samples.clear();
        loop {
            match self.step() {
                Ok(false) => continue,
                Ok(true) => {
                    self.frame += 1;
                    return Ok(self.frame);
                }
                Err(f) => {
                    self.fault = Some(Fault {
                        pc: f.pc,
                        opcode: f.opcode,
                    });
                    return Err(f);
                }
            }
        }
    }
    /// Copy before advancing or resetting.
    /// ```compile_fail
    /// fn stale(m:&mut nes_core::Machine){
    /// let view=m.rgba();
    /// m.reset();
    /// println!("{}",view[0]);
    /// }
    /// ```
    pub fn rgba(&self) -> &[u8] {
        self.board.ppu.rgba()
    }
    /// ```compile_fail
    /// fn stale(m:&mut nes_core::Machine){
    /// let view=m.pcm();
    /// m.run_frame().unwrap();
    /// println!("{}",view.len());
    /// }
    /// ```
    pub fn pcm(&self) -> &[i16] {
        &self.samples
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Access::{Read, Write};
    fn rom() -> Vec<u8> {
        let mut r = vec![0; 24592];
        r[..6].copy_from_slice(b"NES\x1a\x01\x01");
        r[16..19].copy_from_slice(&[0x4c, 0, 128]);
        r[16 + 0x3ffd] = 128;
        r
    }
    #[test]
    fn lifetime_and_frames() {
        let mut r = rom();
        let mut m = Machine::load(&r).unwrap();
        r.fill(0);
        assert_eq!(Machine::load(&r).err(), Some(LoadError::Header));
        m.set_pad(0, 129).unwrap();
        assert_eq!(m.set_pad(2, 0), Err(PadError::InvalidPort));
        for i in 0..4 {
            assert_eq!(m.run_frame(), Ok(i + 1));
            let dots = 241 * 341 + 2 + i * 89342;
            assert_eq!(m.cycle, dots / 3);
            assert_eq!(
                m.phase,
                [Phase::Bus, Phase::Ppu1, Phase::Ppu2][(dots % 3) as usize]
            );
        }
        let image = m.rgba().to_vec();
        let sound = m.pcm().to_vec();
        m.bus.access(&mut m.board, Write(2, 42));
        m.reset();
        assert_eq!(m.bus.access(&mut m.board, Read(0x802)), 42);
        m.board.write(0x4016, 1);
        assert_eq!(m.board.read(0x4016), 1);
        assert!(m.pcm().is_empty());
        assert!(m.rgba().chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
        assert_eq!(m.run_frame(), Ok(5));
        drop(m);
        assert_eq!(image.len(), RGBA_LEN);
        assert!((798..=799).contains(&sound.len()));
    }
    #[test]
    fn t3_vblank_during_dma() {
        let mut r = rom();
        // The NMI vector leads to a deliberate fault after DMA resumes.
        r[16 + 0x3ffa..16 + 0x4000].copy_from_slice(&[0, 0x90, 0, 128, 0, 0xa0]);
        r[16 + 0x1000] = 2;
        r[16 + 0x2000] = 3;
        let mut m = Machine::load(&r).unwrap();
        m.board.write(0x2000, 128);
        for _ in 0..27001 * 5 {
            assert!(!m.step().unwrap())
        }
        m.bus.access(&mut m.board, Write(0x4014, 2));
        assert_eq!(m.run_frame(), Ok(1));
        assert!(m.lines.nmi_pending);
        assert_eq!(
            m.run_frame(),
            Err(Fault {
                pc: 0x9000,
                opcode: 2
            })
        );
        assert_eq!(
            m.run_frame(),
            Err(Fault {
                pc: 0x9000,
                opcode: 2
            })
        );
    }
    #[test]
    fn t3_real_ppu() {
        for (start, stall) in [(9, 513), (10, 514)] {
            let mut m = Machine::load(&rom()).unwrap();
            for _ in 0..start * 5 {
                assert!(!m.step().unwrap())
            }
            for i in 0..256 {
                m.bus.access(&mut m.board, Write(512 + i, i as u8));
            }
            m.bus.access(&mut m.board, Write(0x2003, 0));
            m.bus.access(&mut m.board, Write(0x4014, 2));
            for _ in 0..(stall - 1) * 5 {
                assert!(!m.step().unwrap())
            }
            m.board.write(0x2003, 255);
            assert_eq!(m.board.read(0x2004), 0);
            for _ in 0..5 {
                assert!(!m.step().unwrap())
            }
            for i in 0..=255 {
                m.board.write(0x2003, i);
                assert_eq!(m.board.read(0x2004), i);
            }
            // Measure remaining dots using the PPU's own vblank edge.
            let mut left = 1;
            while !m.board.ppu.tick(m.board.cart.chr(), &mut m.lines) {
                left += 1;
                assert!(left < 89342)
            }
            assert_eq!(241 * 341 + 2 - left - start * 3, stall * 3);
        }
    }
}
