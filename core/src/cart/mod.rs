use crate::LoadError;

const HEADER: usize = 16;
const BANK: usize = 16384;
const CHR: usize = 8192;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirroring {
    Horizontal,
    Vertical,
}

pub struct Cartridge {
    prg: Box<[u8]>,
    chr: Box<[u8]>,
    mirroring: Mirroring,
}

impl Cartridge {
    pub fn load(bytes: &[u8]) -> Result<Self, LoadError> {
        if bytes.len() > HEADER + 2 * BANK + CHR {
            return Err(LoadError::Length);
        }
        if bytes.len() < HEADER || !bytes.starts_with(b"NES\x1a") {
            return Err(LoadError::Header);
        }
        // Only the mirroring flag is allowed in header bytes 6 through 15.
        if !matches!(bytes[4], 1 | 2)
            || bytes[5] != 1
            || bytes[6] > 1
            || bytes[7..HEADER].iter().any(|&v| v != 0)
        {
            return Err(LoadError::Unsupported);
        }
        let chr_start = usize::from(bytes[4])
            .checked_mul(BANK)
            .and_then(|n| HEADER.checked_add(n))
            .ok_or(LoadError::Length)?;
        if chr_start.checked_add(CHR) != Some(bytes.len()) {
            return Err(LoadError::Length);
        }
        Ok(Self {
            prg: bytes[HEADER..chr_start].into(),
            chr: bytes[chr_start..].into(),
            mirroring: if bytes[6] == 0 {
                Mirroring::Horizontal
            } else {
                Mirroring::Vertical
            },
        })
    }

    /// CPU $8000-$FFFF. The bus ignores writes to ROM.
    pub fn cpu_read(&self, addr: u16) -> u8 {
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
}
