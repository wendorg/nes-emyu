use crate::Access::{self, Read, Write};
use crate::{cpu::Cpu, Fault, Lines};

/// Device adapter receives canonical addresses; pad reads return D0.
pub trait Devices {
    fn read(&mut self, address: u16) -> u8;
    fn write(&mut self, address: u16, value: u8);
}
#[derive(Default)]
struct Dma {
    page: u8,
    index: u8,
    latch: u8,
    active: bool,
    align: bool,
    halt: u16,
}
pub struct Bus {
    ram: [u8; 2048],
    open: u8,
    dma: Option<Dma>,
}
impl Default for Bus {
    fn default() -> Self {
        Self {
            ram: [0; 2048],
            open: 0,
            dma: None,
        }
    }
}
impl Bus {
    pub fn reset(&mut self) {
        self.dma = None;
        self.open = 0
    }
    pub fn access(&mut self, d: &mut impl Devices, a: Access) -> u8 {
        self.open = match a {
            Read(addr) => match addr {
                0..=0x1fff => self.ram[addr as usize & 2047],
                0x2000..=0x3fff => d.read(addr & 0x2007),
                0x4015 | 0x8000..=0xffff => d.read(addr),
                0x4016 | 0x4017 => self.open & 0xe0 | d.read(addr) & 1,
                _ => self.open,
            },
            Write(addr, v) => {
                match addr {
                    0..=0x1fff => self.ram[addr as usize & 2047] = v,
                    0x2000..=0x3fff => d.write(addr & 0x2007, v),
                    0x4014 => {
                        self.dma = Some(Dma {
                            page: v,
                            ..Default::default()
                        })
                    }
                    0x4015 => d.write(addr, v & 15),
                    0x8000..=0xffff | 0x4000..=0x400f | 0x4016 | 0x4017 => d.write(addr, v),
                    _ => {}
                }
                v
            }
        };
        self.open
    }
    /// One bus phase. Caller clocks APU and PPU even during stalls.
    pub fn tick(
        &mut self,
        cpu: &mut Cpu,
        lines: &mut Lines,
        cycle: u64,
        d: &mut impl Devices,
    ) -> Result<(), Fault> {
        let even = cycle & 1 == 0;
        if let Some(mut dma) = self.dma.take() {
            if dma.active {
                if dma.align {
                    self.access(d, Read(dma.halt));
                    dma.align = false
                } else if even {
                    dma.latch = self.access(d, Read(u16::from_be_bytes([dma.page, dma.index])))
                } else {
                    self.access(d, Write(0x2004, dma.latch));
                    if dma.index == 255 {
                        return Ok(());
                    }
                    dma.index += 1
                }
                self.dma = Some(dma);
                return Ok(());
            }
            self.dma = Some(dma);
        }
        cpu.tick(lines, |a| {
            if let (Read(addr), Some(dma)) = (a, self.dma.as_mut()) {
                dma.active = true;
                dma.align = even;
                dma.halt = addr;
                self.access(d, a);
                return None;
            }
            Some(self.access(d, a))
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Mock {
        mem: Vec<u8>,
        oam: Vec<u8>,
        dots: usize,
    }
    impl Default for Mock {
        fn default() -> Self {
            let mut mem = vec![0; 65536];
            mem[0xfffd] = 0x80;
            Self {
                mem,
                oam: vec![],
                dots: 0,
            }
        }
    }
    impl Devices for Mock {
        fn read(&mut self, a: u16) -> u8 {
            self.mem[a as usize]
        }
        fn write(&mut self, a: u16, v: u8) {
            if a == 0x2004 {
                self.oam.push(v)
            }
            self.mem[a as usize] = v
        }
    }
    #[test]
    fn t2() {
        let (mut bus, mut cpu, mut d, mut l) = (
            Bus::default(),
            Cpu::default(),
            Mock::default(),
            Lines::default(),
        );
        d.mem[0x8000..0x8006].copy_from_slice(&[0xa9, 1, 0x69, 2, 0x85, 2]);
        for i in 0..13 {
            bus.tick(&mut cpu, &mut l, i, &mut d).unwrap()
        }
        assert_eq!(bus.ram[2], 0);
        bus.tick(&mut cpu, &mut l, 13, &mut d).unwrap();
        assert_eq!(bus.access(&mut d, Read(0x802)), 3);
        bus.access(&mut d, Write(0x2008, 42));
        assert_eq!(d.mem[0x2000], 42);
    }
    #[test]
    fn t3() {
        for start in [9, 10] {
            let (mut bus, mut cpu, mut d, mut l) = (
                Bus::default(),
                Cpu::default(),
                Mock::default(),
                Lines::default(),
            );
            d.mem[0x8000] = 0x58;
            d.mem[0xfffb] = 0x90;
            d.mem[0xffff] = 0xa0;
            for i in 0..9 {
                bus.tick(&mut cpu, &mut l, i, &mut d).unwrap()
            }
            for i in 0..256 {
                bus.access(&mut d, Write(512 + i, i as u8));
            }
            bus.access(&mut d, Write(0x2003, 0));
            bus.access(&mut d, Write(0x4014, 2));
            let mut elapsed = 0;
            while bus.dma.is_some() {
                assert!(elapsed < 514);
                if elapsed == 30 {
                    l.nmi_pending = true;
                    l.irq_level = true
                }
                bus.tick(&mut cpu, &mut l, start + elapsed, &mut d).unwrap();
                elapsed += 1;
                d.dots += 3;
            }
            assert_eq!(elapsed, if start == 9 { 513 } else { 514 });
            assert_eq!(d.dots, if start == 9 { 1539 } else { 1542 });
            assert_eq!(d.oam, (0..=255).collect::<Vec<u8>>());
            assert!(l.nmi_pending);
            for i in 0..7 {
                bus.tick(&mut cpu, &mut l, i, &mut d).unwrap()
            }
            assert!(!l.nmi_pending);
            assert_eq!(bus.open, 0x90);
        }
    }
}
