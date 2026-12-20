use crate::{
    Access::{self, Read, Write},
    Fault, Lines,
};
const C: u8 = 1;
const Z: u8 = 2;
const I: u8 = 4;
const V: u8 = 64;
const N: u8 = 128;
#[derive(Clone, Copy, Default)]
struct Reg {
    pc: u16,
    s: u8,
    p: u8,
    a: u8,
    x: u8,
    y: u8,
}
#[derive(Clone, Copy, PartialEq)]
enum Entry {
    Reset,
    Nmi,
    Irq,
    Normal,
}
pub struct Cpu {
    r: Reg,
    entry: Entry,
    history: [u8; 7],
    len: usize,
}
impl Default for Cpu {
    fn default() -> Self {
        Self {
            r: Reg {
                p: 0x24,
                ..Default::default()
            },
            entry: Entry::Reset,
            history: [0; 7],
            len: 0,
        }
    }
}
// Replay only the register calculations from the last instruction boundary.
// Each tick consumes cached replies, issues one new access and yields at the
// next request. Writes are never repeated. Official sequences fit seven slots.
struct Port<'a> {
    history: &'a mut [u8; 7],
    pos: usize,
    len: usize,
    io: &'a mut dyn FnMut(Access) -> Option<u8>,
}
impl Port<'_> {
    fn op(&mut self, a: Access) -> Option<u8> {
        if self.pos > self.len {
            return None;
        }
        if self.pos == self.len {
            self.history[self.pos] = (self.io)(a)?
        }
        self.pos += 1;
        Some(self.history[self.pos - 1])
    }
    fn read(&mut self, a: u16) -> Option<u8> {
        self.op(Read(a))
    }
    fn word(&mut self, a: u16) -> Option<u16> {
        Some(u16::from_le_bytes([
            self.read(a)?,
            self.read(a.wrapping_add(1))?,
        ]))
    }
}
impl Cpu {
    pub fn reset(&mut self) {
        self.entry = Entry::Reset;
        self.len = 0
    }
    pub(crate) fn tick(
        &mut self,
        l: &mut Lines,
        mut io: impl FnMut(Access) -> Option<u8>,
    ) -> Result<(), Fault> {
        if self.len == 0 && self.entry != Entry::Reset {
            self.entry = if l.nmi_pending {
                Entry::Nmi
            } else if l.irq_level && self.r.p & I == 0 {
                Entry::Irq
            } else {
                Entry::Normal
            };
        }
        let mut r = self.r;
        let mut b = Port {
            history: &mut self.history,
            pos: 0,
            len: self.len,
            io: &mut io,
        };
        let done = r.run(&mut b, self.entry);
        if b.pos > self.len {
            if self.len == 0 && self.entry == Entry::Nmi {
                l.nmi_pending = false
            }
            self.len = b.pos;
        }
        if let Some(result) = done {
            result?;
            self.r = r;
            self.len = 0;
            self.entry = Entry::Normal
        }
        Ok(())
    }
}
impl Reg {
    fn flag(&mut self, f: u8, on: bool) {
        self.p = (self.p & !f) | if on { f } else { 0 }
    }
    fn nz(&mut self, v: u8) -> u8 {
        self.flag(N, v & N != 0);
        self.flag(Z, v == 0);
        v
    }
    fn adc(&mut self, v: u8) {
        let sum = self.a as u16 + v as u16 + (self.p & C) as u16;
        self.flag(C, sum > 255);
        self.flag(V, (!(self.a ^ v) & (self.a ^ sum as u8) & N) != 0);
        self.a = self.nz(sum as u8)
    }
    fn cmp(&mut self, a: u8, v: u8) {
        self.flag(C, a >= v);
        self.nz(a.wrapping_sub(v));
    }
    fn fetch(&mut self, b: &mut Port) -> Option<u8> {
        let v = b.read(self.pc)?;
        self.pc = self.pc.wrapping_add(1);
        Some(v)
    }
    fn push(&mut self, b: &mut Port, v: u8) -> Option<()> {
        b.op(Write(256 + self.s as u16, v))?;
        self.s = self.s.wrapping_sub(1);
        Some(())
    }
    fn pull(&mut self, b: &mut Port) -> Option<u8> {
        self.s = self.s.wrapping_add(1);
        b.read(256 + self.s as u16)
    }
    fn modify(&mut self, group: u8, v: u8) -> u8 {
        let carry = self.p & C;
        let result = match group {
            0 => v << 1,
            1 => v << 1 | carry,
            2 => v >> 1,
            3 => v >> 1 | carry << 7,
            6 => v.wrapping_sub(1),
            7 => v.wrapping_add(1),
            _ => unreachable!(),
        };
        if group < 4 {
            self.flag(C, v & if group < 2 { N } else { C } != 0)
        }
        self.nz(result)
    }
    fn run(&mut self, b: &mut Port, entry: Entry) -> Option<Result<(), Fault>> {
        let pc = self.pc;
        let op = if entry == Entry::Normal {
            self.fetch(b)?
        } else {
            b.read(pc)?;
            0
        };
        let g = op >> 5;
        match op {
            0 => {
                if entry == Entry::Normal {
                    self.fetch(b)?;
                } else {
                    b.read(pc)?;
                }
                if entry == Entry::Reset {
                    for _ in 0..3 {
                        b.read(256 + self.s as u16)?;
                        self.s = self.s.wrapping_sub(1)
                    }
                } else {
                    self.push(b, (self.pc >> 8) as u8)?;
                    self.push(b, self.pc as u8)?;
                    self.push(b, self.p | if entry == Entry::Normal { 16 } else { 0 })?;
                }
                self.p |= I;
                self.pc = b.word(match entry {
                    Entry::Reset => 0xfffc,
                    Entry::Nmi => 0xfffa,
                    _ => 0xfffe,
                })?;
            }
            0x20 => {
                let lo = self.fetch(b)?;
                b.read(256 + self.s as u16)?;
                self.push(b, (self.pc >> 8) as u8)?;
                self.push(b, self.pc as u8)?;
                self.pc = u16::from_le_bytes([lo, self.fetch(b)?]);
            }
            0x4c | 0x6c => {
                let a = b.word(self.pc)?;
                self.pc = if op == 0x4c {
                    a
                } else {
                    u16::from_le_bytes([b.read(a)?, b.read(a & 0xff00 | a.wrapping_add(1) & 255)?])
                }
            }
            8 | 0x48 => {
                b.read(self.pc)?;
                self.push(b, if op == 8 { self.p | 16 } else { self.a })?
            }
            0x28 | 0x68 | 0x40 | 0x60 => {
                b.read(self.pc)?;
                b.read(256 + self.s as u16)?;
                if matches!(op, 0x28 | 0x40) {
                    self.p = self.pull(b)? & !16 | 32
                }
                if op == 0x68 {
                    let v = self.pull(b)?;
                    self.a = self.nz(v)
                }
                if matches!(op, 0x40 | 0x60) {
                    self.pc = u16::from_le_bytes([self.pull(b)?, self.pull(b)?]);
                    if op == 0x60 {
                        self.fetch(b)?;
                    }
                }
            }
            _ if op & 31 == 16 => {
                let offset = self.fetch(b)? as i8;
                if (self.p & [N, V, C, Z][g as usize / 2] != 0) == (g & 1 != 0) {
                    b.read(self.pc)?;
                    let target = self.pc.wrapping_add_signed(offset as i16);
                    if target >> 8 != self.pc >> 8 {
                        b.read(self.pc & 0xff00 | target & 255)?;
                    }
                    self.pc = target
                }
            }
            _ if matches!(op & 31, 0x18 | 0x0a | 0x1a)
                || matches!(op, 0x88 | 0xa8 | 0xc8 | 0xe8) =>
            {
                match op {
                    0x18 | 0x38 | 0x58 | 0x78 | 0xb8 | 0xd8 | 0xf8 => {
                        self.flag([C, I, V, 8][g as usize / 2], g & 1 != 0 && g != 5)
                    }
                    0x0a | 0x2a | 0x4a | 0x6a => self.a = self.modify(g, self.a),
                    0x88 => self.y = self.nz(self.y.wrapping_sub(1)),
                    0xc8 => self.y = self.nz(self.y.wrapping_add(1)),
                    0xca => self.x = self.nz(self.x.wrapping_sub(1)),
                    0xe8 => self.x = self.nz(self.x.wrapping_add(1)),
                    0x8a => self.a = self.nz(self.x),
                    0x98 => self.a = self.nz(self.y),
                    0xaa => self.x = self.nz(self.a),
                    0xa8 => self.y = self.nz(self.a),
                    0xba => self.x = self.nz(self.s),
                    0x9a => self.s = self.x,
                    0xea => {}
                    _ => return Some(Err(Fault { pc, opcode: op })),
                }
                b.read(self.pc)?;
            }
            _ => {
                let mode = op & 31;
                // Low five bits select addressing, high three select the operation.
                let valid = match op & 3 {
                    1 => op != 0x89,
                    2 => match mode {
                        6 | 14 => true,
                        22 => true,
                        30 => g != 4,
                        2 => g == 5,
                        _ => false,
                    },
                    0 => match mode {
                        0 => g >= 5,
                        4 | 12 => g == 1 || g >= 4,
                        20 => matches!(g, 4 | 5),
                        28 => g == 5,
                        _ => false,
                    },
                    _ => false,
                };
                if !valid {
                    return Some(Err(Fault { pc, opcode: op }));
                }
                let store = g == 4;
                let rmw = op & 3 == 2 && !matches!(g, 4 | 5);
                let arg = self.fetch(b)?;
                let index = if matches!(op, 0x96 | 0xb6 | 0xbe) || matches!(mode, 17 | 25) {
                    self.y
                } else {
                    self.x
                };
                let addr = match mode {
                    0 | 2 | 9 => None,
                    4..=6 => Some(arg as u16),
                    20..=22 => {
                        b.read(arg as u16)?;
                        Some(arg.wrapping_add(index) as u16)
                    }
                    _ => {
                        let base = if matches!(mode, 1 | 17) {
                            let z = if mode == 1 {
                                b.read(arg as u16)?;
                                arg.wrapping_add(self.x)
                            } else {
                                arg
                            };
                            u16::from_le_bytes([
                                b.read(z as u16)?,
                                b.read(z.wrapping_add(1) as u16)?,
                            ])
                        } else {
                            u16::from_le_bytes([arg, self.fetch(b)?])
                        };
                        if mode >= 16 {
                            let target = base.wrapping_add(index as u16);
                            if store || rmw || target >> 8 != base >> 8 {
                                b.read(base & 0xff00 | target & 255)?;
                            }
                            Some(target)
                        } else {
                            Some(base)
                        }
                    }
                };
                if store {
                    b.op(Write(
                        addr.unwrap(),
                        match op & 3 {
                            0 => self.y,
                            1 => self.a,
                            _ => self.x,
                        },
                    ))?;
                } else {
                    let v = if let Some(a) = addr { b.read(a)? } else { arg };
                    if rmw {
                        let a = addr.unwrap();
                        b.op(Write(a, v))?;
                        b.op(Write(a, self.modify(g, v)))?;
                    } else {
                        match (op & 3, g) {
                            (1, 0) => self.a = self.nz(self.a | v),
                            (1, 1) => self.a = self.nz(self.a & v),
                            (1, 2) => self.a = self.nz(self.a ^ v),
                            (1, 3) => self.adc(v),
                            (1, 5) => self.a = self.nz(v),
                            (1, 6) => self.cmp(self.a, v),
                            (1, 7) => self.adc(!v),
                            (2, 5) => self.x = self.nz(v),
                            (0, 5) => self.y = self.nz(v),
                            (0, 6) => self.cmp(self.y, v),
                            (0, 7) => self.cmp(self.x, v),
                            (0, 1) => {
                                self.p = self.p & 0x3f | v & 0xc0;
                                self.flag(Z, self.a & v == 0)
                            }
                            _ => unreachable!(),
                        }
                    }
                }
            }
        }
        Some(Ok(()))
    }
}
#[test]
fn decode() {
    let mut count = 0;
    for opcode in 0..=255 {
        let mut cpu = Cpu {
            entry: Entry::Normal,
            ..Default::default()
        };
        let mut lines = Lines::default();
        for i in 0..7 {
            if let Err(f) = cpu.tick(&mut lines, |_| Some(if i == 0 { opcode } else { 0 })) {
                assert_eq!(f, Fault { pc: 0, opcode });
                break;
            }
            if cpu.len == 0 {
                count += 1;
                break;
            }
            assert!(i < 6);
        }
    }
    assert_eq!(count, 151)
}
