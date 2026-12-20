use crate::PadError;

#[derive(Default)]
pub struct Pads {
    live: [u8; 2],
    shift: [u8; 2],
    strobe: bool,
}

impl Pads {
    pub fn set_pad(&mut self, port: u8, mask: u8) -> Result<(), PadError> {
        *self
            .live
            .get_mut(usize::from(port))
            .ok_or(PadError::InvalidPort)? = mask;
        Ok(())
    }

    /// Write to $4016.
    pub fn write(&mut self, value: u8) {
        let high = value & 1 != 0;
        if self.strobe && !high {
            self.shift = self.live;
        }
        self.strobe = high;
    }

    /// Return D0 for port 0 ($4016) or 1 ($4017).
    pub fn read(&mut self, port: usize) -> u8 {
        if self.strobe {
            return self.live[port] & 1;
        }
        let bits = self.shift[port];
        self.shift[port] = (bits >> 1) | 0x80;
        bits & 1
    }
}

#[test]
fn t6_interleaved_reads() {
    let mut pads = Pads::default();
    assert_eq!(pads.set_pad(2, 1), Err(PadError::InvalidPort));
    pads.set_pad(0, 0x81).unwrap();
    pads.set_pad(1, 2).unwrap();
    pads.write(1);
    pads.write(0);
    for (a, b) in b"100000011".iter().zip(b"010000001") {
        assert_eq!(pads.read(0), a - b'0');
        assert_eq!(pads.read(1), b - b'0');
        pads.set_pad(0, 2).unwrap();
        pads.set_pad(1, 1).unwrap();
        pads.write(0);
    }
    assert_eq!(pads.read(0), 1);
    pads.write(1);
    pads.write(0);
    assert_eq!([pads.read(0), pads.read(1)], [0, 1]);
    assert_eq!([pads.read(0), pads.read(1)], [1, 0]);
}

#[test]
fn t6_live_a_and_independent_shifts() {
    let mut pads = Pads::default();
    pads.write(3);
    assert_eq!(pads.read(0), 0);
    pads.set_pad(0, 1).unwrap();
    pads.set_pad(1, 1).unwrap();
    assert_eq!(pads.read(0), 1);
    assert_eq!(pads.read(0), 1);
    pads.write(2);
    assert_eq!(pads.read(0), 1);
    assert_eq!(pads.read(0), 0);
    assert_eq!(pads.read(1), 1);
}
