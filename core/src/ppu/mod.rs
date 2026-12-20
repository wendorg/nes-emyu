use crate::{Lines, RGBA_LEN};

pub struct Ppu {
    vertical: bool,
    ram: [u8; 2048],
    palette: [u8; 32],
    oam: [u8; 256],
    addr: u8,
    ctrl: u8,
    mask: u8,
    status: u8,
    buffer: u8,
    // Current and temporary VRAM addresses, fine X and shared write toggle.
    v: u16,
    t: u16,
    fine: u16,
    second: bool,
    line: u16,
    dot: u16,
    odd: bool,
    sprites: [usize; 8],
    count: usize,
    front: Vec<u8>,
    back: Vec<u8>,
}
impl Ppu {
    pub fn set_vertical(&mut self, v: bool) {
        self.vertical = v
    }
    // Approximate one filtered A12 rise per rendered scanline.
    pub fn mapper_clock(&self) -> bool {
        (self.line < 240 || self.line == 261) && self.dot == 260 && self.mask & 0x18 != 0
    }

    pub fn new(vertical: bool) -> Self {
        let front = [0, 0, 0, 255].repeat(RGBA_LEN / 4);
        Self {
            vertical,
            ram: [0; 2048],
            palette: [0; 32],
            oam: [0; 256],
            addr: 0,
            ctrl: 0,
            mask: 0,
            status: 0,
            buffer: 0,
            v: 0,
            t: 0,
            fine: 0,
            second: false,
            line: 0,
            dot: 0,
            odd: false,
            sprites: [0; 8],
            count: 0,
            back: front.clone(),
            front,
        }
    }
    pub fn reset(&mut self) {
        *self = Self {
            ram: self.ram,
            palette: self.palette,
            oam: self.oam,
            ..Self::new(self.vertical)
        }
    }
    pub fn rgba(&self) -> &[u8] {
        &self.front
    }
    fn nt(&self, a: u16) -> usize {
        let bank = (a >> if self.vertical { 10 } else { 11 }) & 1;
        (bank * 1024 + (a & 1023)) as usize
    }
    fn pal(a: u16) -> usize {
        (a & if a & 3 == 0 { 15 } else { 31 }) as usize
    }
    fn advance(&mut self) {
        self.v = (self.v + if self.ctrl & 4 == 0 { 1 } else { 32 }) & 0x7fff
    }
    pub fn read(&mut self, reg: u16, chr: &[u8]) -> u8 {
        match reg & 7 {
            2 => {
                let s = self.status;
                self.status &= 127;
                self.second = false;
                s
            }
            4 => self.oam[self.addr as usize],
            7 => {
                let a = self.v & 0x3fff;
                self.advance();
                let old = self.buffer;
                self.buffer = if a < 8192 {
                    chr[a as usize]
                } else {
                    self.ram[self.nt(a)]
                };
                if a >= 0x3f00 {
                    self.palette[Self::pal(a)] & self.color_mask()
                } else {
                    old
                }
            }
            _ => 0,
        }
    }
    pub fn write(&mut self, reg: u16, data: u8, lines: &mut Lines) {
        let d = data as u16;
        match reg & 7 {
            0 => {
                if self.status & 128 != 0 && self.ctrl & 128 == 0 && data & 128 != 0 {
                    lines.nmi_pending = true
                }
                self.ctrl = data;
                self.t = (self.t & !0xc00) | ((d & 3) << 10)
            }
            1 => self.mask = data,
            3 => self.addr = data,
            4 => {
                self.oam[self.addr as usize] = data;
                self.addr = self.addr.wrapping_add(1)
            }
            5 => {
                if self.second {
                    self.t = (self.t & 0xc1f) | ((d & 248) << 2) | ((d & 7) << 12)
                } else {
                    self.t = (self.t & !31) | (d >> 3);
                    self.fine = d & 7
                }
                self.second = !self.second
            }
            6 => {
                if self.second {
                    self.t = (self.t & 0x7f00) | d;
                    self.v = self.t
                } else {
                    self.t = (self.t & 255) | ((d & 63) << 8)
                }
                self.second = !self.second
            }
            7 => {
                let a = self.v & 0x3fff;
                self.advance();
                if a >= 0x3f00 {
                    self.palette[Self::pal(a)] = data & 63
                } else if a >= 8192 {
                    let i = self.nt(a);
                    self.ram[i] = data
                }
            }
            _ => (),
        }
    }
    fn next_x(v: u16) -> u16 {
        if v & 31 == 31 {
            (v & !31) ^ 1024
        } else {
            v + 1
        }
    }
    fn next_y(&mut self) {
        if self.v & 0x7000 != 0x7000 {
            self.v += 4096;
            return;
        }
        let y = (self.v >> 5) & 31;
        self.v &= 0xc1f;
        match y {
            29 => self.v ^= 2048,
            31 => (),
            _ => self.v |= (y + 1) << 5,
        }
    }
    fn pattern(chr: &[u8], row: u16, x: u16) -> u8 {
        let i = row as usize;
        ((chr[i] >> (7 - x)) & 1) | (((chr[i + 8] >> (7 - x)) & 1) << 1)
    }
    fn background(&self, x: u16, chr: &[u8]) -> u8 {
        if self.mask & 8 == 0 || x < 8 && self.mask & 2 == 0 {
            return 0;
        }
        let dx = (x & 7) + self.fine;
        let v = if dx >= 8 {
            Self::next_x(self.v)
        } else {
            self.v
        };
        let tile = self.ram[self.nt(v & 4095)] as u16;
        let row = ((self.ctrl as u16 & 16) << 8) + tile * 16 + (v >> 12);
        let p = Self::pattern(chr, row, dx & 7);
        if p == 0 {
            return 0;
        }
        let attr = self.ram[self.nt((v & 0xc00) | 0x3c0 | ((v >> 4) & 56) | ((v >> 2) & 7))];
        let shift = ((v >> 4) & 4) | (v & 2);
        p | (((attr >> shift) & 3) << 2)
    }
    fn height(&self) -> u16 {
        if self.ctrl & 32 == 0 {
            8
        } else {
            16
        }
    }
    fn select(&mut self) {
        self.count = 0;
        for i in (0..256).step_by(4) {
            if self.line.wrapping_sub(self.oam[i] as u16 + 1) < self.height() {
                if self.count == 8 {
                    self.status |= 32;
                    break;
                }
                self.sprites[self.count] = i;
                self.count += 1;
            }
        }
    }
    fn pixel(&mut self, x: u16, chr: &[u8]) {
        let mut p = self.background(x, chr);
        if self.mask & 16 != 0 && (x >= 8 || self.mask & 4 != 0) {
            for &i in &self.sprites[..self.count] {
                let mut dx = x.wrapping_sub(self.oam[i + 3] as u16);
                if dx >= 8 {
                    continue;
                }
                let tile = self.oam[i + 1] as u16;
                let flags = self.oam[i + 2];
                let mut dy = self.line - self.oam[i] as u16 - 1;
                let h = self.height();
                if dy >= h {
                    continue;
                }
                if flags & 128 != 0 {
                    dy = h - 1 - dy
                }
                if flags & 64 != 0 {
                    dx = 7 - dx
                }
                let base = if h == 16 {
                    (tile & 1) * 4096 + (tile & 254) * 16 + (dy / 8) * 16
                } else {
                    (self.ctrl as u16 & 8) * 512 + tile * 16
                };
                let s = Self::pattern(chr, base + dy % 8, dx);
                if s == 0 {
                    continue;
                }
                if i == 0 && p != 0 && x < 255 {
                    self.status |= 64
                }
                if p == 0 || flags & 32 == 0 {
                    p = 16 + (flags & 3) * 4 + s
                }
                break;
            }
        }
        let color = RGB[(self.palette[p as usize] & self.color_mask()) as usize];
        let index = (self.line as usize * 256 + x as usize) * 4;
        for c in 0..3 {
            let mut value = (color >> (16 - c * 8)) as u8;
            if self.mask & 0xe0 & !(32 << c) != 0 {
                value = (value as u16 * 3 / 4) as u8
            }
            self.back[index + c] = value;
        }
    }
    fn color_mask(&self) -> u8 {
        if self.mask & 1 != 0 {
            48
        } else {
            63
        }
    }
    /// Execute one dot. True when a complete frame becomes available.
    pub fn tick(&mut self, chr: &[u8], lines: &mut Lines) -> bool {
        let ready = self.line == 241 && self.dot == 1;
        if ready {
            self.status |= 128;
            lines.nmi_pending |= self.ctrl & 128 != 0;
            std::mem::swap(&mut self.front, &mut self.back)
        }
        let pre = self.line == 261;
        let render = self.mask & 24 != 0;
        if pre && self.dot == 1 {
            self.status = 0
        }
        if self.line < 240 && (1..=256).contains(&self.dot) {
            if self.dot == 1 {
                if render {
                    self.select()
                } else {
                    self.count = 0
                }
            }
            self.pixel(self.dot - 1, chr);
        }
        // Direct tile reads replace prefetch, so X advances on visible tile boundaries.
        if render && (pre || self.line < 240) {
            if self.dot > 0 && self.dot <= 256 && self.dot % 8 == 0 {
                self.v = Self::next_x(self.v)
            }
            if self.dot == 256 {
                self.next_y()
            }
            if self.dot == 257 {
                self.v = (self.v & !0x41f) | (self.t & 0x41f)
            }
            if pre && (280..=304).contains(&self.dot) {
                self.v = (self.v & 0x41f) | (self.t & !0x41f)
            }
        }
        self.dot += 1;
        if self.dot == 341 || pre && self.dot == 340 && self.odd && render {
            self.dot = 0;
            self.line += 1;
            if pre {
                self.line = 0;
                self.odd = !self.odd
            }
        }
        ready
    }
}
const RGB: [u32; 64] = [
    0x545454, 0x001e74, 0x081090, 0x300088, 0x440064, 0x5c0030, 0x540400, 0x3c1800, 0x202a00,
    0x083a00, 0x004000, 0x003c00, 0x00323c, 0, 0, 0, 0x989698, 0x084cc4, 0x3032ec, 0x5c1ee4,
    0x8814b0, 0xa01464, 0x982220, 0x783c00, 0x545a00, 0x287200, 0x087c00, 0x007628, 0x006678, 0, 0,
    0, 0xeceeec, 0x4c9aec, 0x787cec, 0xb062ec, 0xe454ec, 0xec58b4, 0xec6a64, 0xd48820, 0xa0aa00,
    0x74c400, 0x4cd020, 0x38cc6c, 0x38b4cc, 0x3c3c3c, 0, 0, 0xeceeec, 0xa8ccec, 0xbcbcec, 0xd4b2ec,
    0xecaeec, 0xecaed4, 0xecb4b0, 0xe4c490, 0xccd278, 0xb4de78, 0xa8e290, 0x98e2b4, 0xa0d6e4,
    0xa0a2a0, 0, 0,
];
#[cfg(test)]
mod tests;
