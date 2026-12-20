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

/// Contract stub. Device integration replaces the pattern and square wave.
pub struct Machine {
    _rom: Vec<u8>,
    _ram: [u8; 2048],
    pads: [u8; 2],
    frame: u64,
    image: Vec<u8>,
    samples: Vec<i16>,
}
impl Machine {
    pub fn load(bytes: &[u8]) -> Result<Self, LoadError> {
        if bytes.len() > 40976 {
            return Err(LoadError::Length);
        }
        if bytes.len() < 16 || &bytes[..4] != b"NES\x1a" {
            return Err(LoadError::Header);
        }
        if !matches!(bytes[4], 1 | 2)
            || bytes[5] != 1
            || bytes[6] > 1
            || bytes[7..16].iter().any(|&v| v != 0)
        {
            return Err(LoadError::Unsupported);
        }
        if bytes.len() != 16 + usize::from(bytes[4]) * 16384 + 8192 {
            return Err(LoadError::Length);
        }
        let mut m = Self {
            _rom: bytes.to_vec(),
            _ram: [0; 2048],
            pads: [0; 2],
            frame: 0,
            image: vec![0; RGBA_LEN],
            samples: Vec::new(),
        };
        m.reset();
        Ok(m)
    }
    pub fn reset(&mut self) {
        self.samples.clear();
        for p in self.image.chunks_exact_mut(4) {
            p.copy_from_slice(&[0, 0, 0, 255])
        }
    }
    pub fn set_pad(&mut self, port: u8, mask: u8) -> Result<(), PadError> {
        *self
            .pads
            .get_mut(port as usize)
            .ok_or(PadError::InvalidPort)? = mask;
        Ok(())
    }
    pub fn run_frame(&mut self) -> Result<u64, Fault> {
        self.frame += 1;
        for (i, p) in self.image.chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(&[self.pads[0], self.pads[1], (i / 256) as u8, 255])
        }
        self.samples.clear();
        self.samples
            .extend((0..800).map(|i| if i % 100 < 50 { 1024 } else { -1024 }));
        Ok(self.frame)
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
        &self.image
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
#[test]
fn stub_lifetime() {
    let mut rom = vec![0; 24592];
    rom[..6].copy_from_slice(b"NES\x1a\x01\x01");
    let mut m = Machine::load(&rom).unwrap();
    rom.fill(0);
    assert_eq!(Machine::load(&rom).err(), Some(LoadError::Header));
    assert_eq!(m._rom[0], 78);
    m.set_pad(0, 129).unwrap();
    m.set_pad(1, 2).unwrap();
    assert_eq!(m.set_pad(2, 0), Err(PadError::InvalidPort));
    assert_eq!(m.run_frame(), Ok(1));
    let image = m.rgba().to_vec();
    let sound = m.pcm().to_vec();
    m.set_pad(0, 0).unwrap();
    assert_eq!(m.run_frame(), Ok(2));
    assert_eq!(m.rgba()[0], 0);
    m.reset();
    assert!(m.pcm().is_empty());
    assert_eq!(m.rgba()[1], 0);
    drop(m);
    assert_eq!(image.len(), 245760);
    assert!(image
        .chunks_exact(4)
        .enumerate()
        .all(|(i, p)| p == [129, 2, (i / 256) as u8, 255]));
    assert_eq!(sound.len(), 800);
    assert_eq!((sound[0], sound[50]), (1024, -1024));
}
