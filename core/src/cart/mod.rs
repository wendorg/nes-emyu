use crate::LoadError;

const HEADER: usize = 16;
const BANK: usize = 16384;
const CHR: usize = 8192;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirroring {
    Horizontal,
    Vertical,
}

#[derive(Default)]
struct Mmc3 {
    select: u8,
    banks: [u8; 8],
    rom: Box<[u8]>,
    latch: u8,
    counter: u8,
    reload: bool,
    enabled: bool,
    pending: bool,
}

pub struct Cartridge {
    mapper: Option<Mmc3>,
    prg: Box<[u8]>,
    chr: Box<[u8]>,
    mirroring: Mirroring,
}

impl Cartridge {
    pub fn load(bytes: &[u8]) -> Result<Self, LoadError> {
        if bytes.len() > HEADER + 2 * BANK + 4 * CHR {
            return Err(LoadError::Length);
        }
        if bytes.len() < HEADER || !bytes.starts_with(b"NES\x1a") {
            return Err(LoadError::Header);
        }
        let mmc = matches!((bytes[4], bytes[5], bytes[6]), (2, 4, 0x40 | 0x41));
        let nrom = matches!((bytes[4], bytes[5], bytes[6]), (1 | 2, 1, 0 | 1));
        if !(mmc || nrom) || bytes[7..HEADER].iter().any(|&v| v != 0) {
            return Err(LoadError::Unsupported);
        }
        let chr_start = usize::from(bytes[4])
            .checked_mul(BANK)
            .and_then(|n| HEADER.checked_add(n))
            .ok_or(LoadError::Length)?;
        if chr_start.checked_add(CHR * bytes[5] as usize) != Some(bytes.len()) {
            return Err(LoadError::Length);
        }
        let mut cart = Self {
            mapper: mmc.then(|| Mmc3 {
                rom: bytes[chr_start..].into(),
                banks: [0, 2, 4, 5, 6, 7, 0, 1],
                ..Default::default()
            }),
            prg: bytes[HEADER..chr_start].into(),
            chr: bytes[chr_start..chr_start + CHR].into(),
            mirroring: if bytes[6] & 1 == 0 {
                Mirroring::Horizontal
            } else {
                Mirroring::Vertical
            },
        };
        cart.refresh();
        Ok(cart)
    }

    // Cache the eight visible 1 KiB pages for the slice-based PPU.
    fn refresh(&mut self) {
        let Some(m) = &self.mapper else { return };
        for (i, page) in self.chr.chunks_exact_mut(1024).enumerate() {
            let j = i ^ ((m.select as usize >> 7) * 4);
            let bank = if j < 4 {
                (m.banks[j / 2] as usize & 30) | (j & 1)
            } else {
                m.banks[j - 2] as usize & 31
            };
            page.copy_from_slice(&m.rom[bank * 1024..(bank + 1) * 1024]);
        }
    }
    pub fn write(&mut self, a: u16, v: u8) {
        let Some(m) = &mut self.mapper else { return };
        match a & 0xe001 {
            0x8000 => {
                let changed = (m.select ^ v) & 128 != 0;
                m.select = v;
                if changed {
                    self.refresh()
                }
            }
            0x8001 => {
                let r = (m.select & 7) as usize;
                m.banks[r] = v;
                if r < 6 {
                    self.refresh()
                }
            }
            0xa000 => {
                self.mirroring = if v & 1 == 0 {
                    Mirroring::Vertical
                } else {
                    Mirroring::Horizontal
                }
            }
            0xc000 => m.latch = v,
            0xc001 => m.reload = true,
            0xe000 => {
                m.enabled = false;
                m.pending = false
            }
            0xe001 => m.enabled = true,
            _ => {}
        }
    }
    pub fn scanline(&mut self) {
        let Some(m) = &mut self.mapper else { return };
        if m.reload || m.counter == 0 {
            m.counter = m.latch;
            m.reload = false
        } else {
            m.counter -= 1
        }
        m.pending |= m.enabled && m.counter == 0;
    }
    pub fn irq(&self) -> bool {
        self.mapper.as_ref().is_some_and(|m| m.pending)
    }

    pub fn cpu_read(&self, addr: u16) -> u8 {
        if let Some(m) = &self.mapper {
            let mut slot = (addr as usize >> 13) & 3;
            if m.select & 64 != 0 && slot & 1 == 0 {
                slot ^= 2
            }
            let bank = [m.banks[6] & 3, m.banks[7] & 3, 2, 3][slot];
            return self.prg[bank as usize * 8192 + (addr as usize & 8191)];
        }
        self.prg[usize::from(addr) & (self.prg.len() - 1)]
    }

    /// Complete 8 KiB CHR-ROM for the PPU.
    pub fn chr(&self) -> &[u8] {
        &self.chr
    }

    /// PPU $0000-$1FFF.
    pub fn ppu_read(&self, addr: u16) -> u8 {
        self.chr[usize::from(addr) & (CHR - 1)]
    }

    pub fn mirroring(&self) -> Mirroring {
        self.mirroring
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom(banks: u8) -> Vec<u8> {
        let end = HEADER + usize::from(banks) * BANK;
        let mut bytes = vec![0; end + CHR];
        bytes[..4].copy_from_slice(b"NES\x1a");
        bytes[4] = banks;
        bytes[5] = 1;
        bytes[HEADER] = 42;
        if banks == 2 {
            bytes[HEADER + BANK] = 99;
        }
        bytes[end - 1] = 7;
        bytes[end] = 8;
        bytes[end + CHR - 1] = 9;
        bytes
    }

    #[test]
    fn chr_returns_entire_pattern_table_pair() {
        let expected: Vec<u8> = (0..8192).map(|i| (i ^ (i >> 8)) as u8).collect();
        for banks in [1, 2] {
            let mut bytes = rom(banks);
            let start = bytes.len() - expected.len();
            bytes[start..].copy_from_slice(&expected);
            let cart = Cartridge::load(&bytes).unwrap();
            assert_eq!(cart.chr(), expected.as_slice());
        }
    }

    #[test]
    fn t1_mapping() {
        for (banks, upper, mirror) in [(1, 42, Mirroring::Horizontal), (2, 99, Mirroring::Vertical)]
        {
            let mut bytes = rom(banks);
            bytes[6] = banks - 1;
            let cart = Cartridge::load(&bytes).unwrap();
            assert_eq!(cart.mirroring(), mirror);
            assert_eq!(cart.cpu_read(0x8000), 42);
            assert_eq!(cart.cpu_read(0xc000), upper);
            assert_eq!(cart.cpu_read(0xffff), 7);
            assert_eq!(cart.ppu_read(0), 8);
            assert_eq!(cart.ppu_read(0x1fff), 9);
        }
    }

    #[test]
    fn t1_reject_invalid_replacement() {
        let mut bytes = rom(1);
        let current = Cartridge::load(&bytes).unwrap();
        let reject = |data: &[u8], error| {
            assert_eq!(Cartridge::load(data).err(), Some(error));
            assert_eq!(current.cpu_read(0x8000), 42);
        };
        reject(&bytes[..15], LoadError::Header);
        bytes[0] = 0;
        reject(&bytes, LoadError::Header);
        bytes[0] = b'N';
        for (index, value) in [
            (4, 0),
            (4, 3),
            (5, 0),
            (5, 2),
            (6, 2),
            (6, 4),
            (6, 8),
            (6, 16),
            (7, 1),
            (7, 2),
            (7, 4),
            (7, 8),
            (7, 16),
            (8, 1),
            (9, 1),
            (15, 1),
        ] {
            let mut bad = bytes.clone();
            bad[index] = value;
            reject(&bad, LoadError::Unsupported);
        }
        for banks in [1, 2] {
            let mut data = rom(banks);
            reject(&data[..data.len() - 1], LoadError::Length);
            data.push(0);
            reject(&data, LoadError::Length);
        }
    }

    #[test]
    fn mmc3_mapping_and_irq() {
        let mut b = rom(2);
        b.resize(65552, 0);
        b[5] = 4;
        b[6] = 0x41;
        for i in 0..32 {
            b[16 + 32768 + i * 1024] = i as u8
        }
        b[16 + 8192] = 17;
        b[16 + 16384] = 23;
        let mut c = Cartridge::load(&b).unwrap();
        c.write(0x8000, 0xc6);
        c.write(0x8001, 1);
        assert_eq!((c.cpu_read(0x8000), c.cpu_read(0xc000)), (23, 17));
        c.write(0x8000, 0x80);
        c.write(0x8001, 31);
        assert_eq!((c.ppu_read(4096), c.ppu_read(5120)), (30, 31));
        c.write(0xc000, 1);
        c.write(0xc001, 0);
        c.write(0xe001, 0);
        c.scanline();
        assert!(!c.irq());
        c.scanline();
        assert!(c.irq());
        c.write(0xe000, 0);
        assert!(!c.irq());
        assert_eq!(Cartridge::load(&b[..65551]).err(), Some(LoadError::Length));
    }
}
