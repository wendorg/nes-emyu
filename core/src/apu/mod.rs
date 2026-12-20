//! NTSC APU. Perform the bus access before tick on each CPU cycle.
const LENGTH: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22,
    192, 24, 72, 26, 16, 28, 32, 30,
];
const NOISE: [u16; 16] = [
    4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
];
const DUTY: [u8; 4] = [0b10, 0b110, 0b11110, 0b11111001];

#[derive(Default)]
struct Envelope {
    start: bool,
    divider: u8,
    decay: u8,
}
impl Envelope {
    fn clock(&mut self, control: u8) {
        if self.start {
            self.start = false;
            self.decay = 15
        } else if self.divider > 0 {
            self.divider -= 1;
            return;
        } else if self.decay > 0 {
            self.decay -= 1
        } else if control & 32 != 0 {
            self.decay = 15
        }
        self.divider = control & 15;
    }
    fn volume(&self, control: u8) -> i16 {
        if control & 16 != 0 {
            (control & 15) as i16
        } else {
            self.decay as i16
        }
    }
}

#[derive(Default)]
struct Pulse {
    period: u16,
    timer: u16,
    step: u8,
    env: Envelope,
    sweep: u8,
    reload: bool,
    divider: u8,
}
impl Pulse {
    fn target(&self, first: bool) -> i32 {
        let p = self.period as i32;
        let delta = p >> (self.sweep & 7);
        if self.sweep & 8 != 0 {
            p - delta - i32::from(first)
        } else {
            p + delta
        }
    }
    fn half(&mut self, first: bool) {
        let next = self.target(first);
        if self.divider == 0
            && self.sweep & 128 != 0
            && self.sweep & 7 != 0
            && self.period >= 8
            && next <= 2047
        {
            self.period = next as u16;
        }
        if self.divider == 0 || self.reload {
            self.reload = false;
            self.divider = (self.sweep >> 4) & 7
        } else {
            self.divider -= 1
        }
    }
}

#[derive(Default)]
struct Triangle {
    period: u16,
    timer: u16,
    step: u8,
    linear: u8,
    reload: bool,
}
#[derive(Default)]
struct Noise {
    timer: u16,
    mode: u8,
    env: Envelope,
    shift: u16,
}

#[derive(Default)]
pub struct Apu {
    pulse: [Pulse; 2],
    tri: Triangle,
    noise: Noise,
    enabled: u8,
    length: [u8; 4],
    control: [u8; 4],
    odd: bool,
    phase: u32,
    frame: u32,
    five: bool,
    pending_five: bool,
    delay: u8,
    inhibit: bool,
    irq: bool,
}

impl Apu {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn reset(&mut self) {
        *self = Self::new()
    }
    pub fn irq(&self) -> bool {
        self.irq
    }
    pub fn read_status(&mut self) -> u8 {
        let mut status = u8::from(self.irq) << 6;
        self.irq = false;
        for (i, len) in self.length.iter().enumerate() {
            if *len != 0 {
                status |= 1 << i
            }
        }
        status
    }
    pub fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0x4000..=0x400f => {
                let i = ((addr & 15) / 4) as usize;
                let reg = addr & 3;
                if reg == 0 {
                    self.control[i] = v
                }
                if reg == 3 && self.enabled & (1 << i) != 0 {
                    self.length[i] = LENGTH[(v >> 3) as usize]
                }
                if i < 2 {
                    let p = &mut self.pulse[i];
                    match reg {
                        1 => {
                            p.sweep = v;
                            p.reload = true
                        }
                        2 => p.period = (p.period & 0x700) | v as u16,
                        3 => {
                            p.period = (p.period & 255) | (((v & 7) as u16) << 8);
                            p.step = 0;
                            p.env.start = true
                        }
                        _ => {}
                    }
                } else {
                    match addr {
                        0x400a => self.tri.period = (self.tri.period & 0x700) | v as u16,
                        0x400b => {
                            self.tri.period = (self.tri.period & 255) | (((v & 7) as u16) << 8);
                            self.tri.reload = true
                        }
                        0x400e => self.noise.mode = v,
                        0x400f => self.noise.env.start = true,
                        _ => {}
                    }
                }
            }
            0x4015 => {
                self.enabled = v & 15;
                for i in 0..4 {
                    if v & (1 << i) == 0 {
                        self.length[i] = 0
                    }
                }
            }
            0x4017 => {
                self.inhibit = v & 64 != 0;
                if self.inhibit {
                    self.irq = false
                }
                self.pending_five = v & 128 != 0;
                self.delay = if self.odd { 4 } else { 3 };
            }
            _ => {}
        }
    }
    fn clock_units(&mut self, half: bool) {
        for (i, p) in self.pulse.iter_mut().enumerate() {
            p.env.clock(self.control[i]);
            if half {
                p.half(i == 0)
            }
        }
        self.noise.env.clock(self.control[3]);
        let t = &mut self.tri;
        if t.reload {
            t.linear = self.control[2] & 127
        } else {
            t.linear = t.linear.saturating_sub(1)
        }
        if self.control[2] & 128 == 0 {
            t.reload = false
        }
        if half {
            for i in 0..4 {
                let halt = if i == 2 { 128 } else { 32 };
                if self.control[i] & halt == 0 {
                    self.length[i] = self.length[i].saturating_sub(1)
                }
            }
        }
    }
    fn sequence(&mut self) {
        if self.delay != 0 {
            self.delay -= 1;
            if self.delay == 0 {
                self.frame = 0;
                self.five = self.pending_five;
                if self.five {
                    self.clock_units(true)
                }
                return;
            }
        }
        self.frame += 1;
        if !self.five && self.frame >= 29828 && !self.inhibit {
            self.irq = true
        }
        match self.frame {
            7457 | 22371 => self.clock_units(false),
            14913 => self.clock_units(true),
            29829 if !self.five => self.clock_units(true),
            29830 if !self.five => self.frame = 0,
            37281 => self.clock_units(true),
            37282 => self.frame = 0,
            _ => {}
        }
    }
    fn mix(&self) -> i16 {
        // Q9 pulse gain. Peak 30*512 + 15*(576+320) fits i16.
        let mut out = 0;
        for (i, p) in self.pulse.iter().enumerate() {
            let ctrl = self.control[i];
            if self.length[i] != 0
                && p.period >= 8
                && p.target(i == 0) <= 2047
                && DUTY[(ctrl >> 6) as usize] & (1 << p.step) != 0
            {
                out += 512 * p.env.volume(ctrl)
            }
        }
        if self.length[2] != 0 && self.tri.linear != 0 {
            let s = self.tri.step;
            out += 576 * i16::from(if s < 16 { 15 - s } else { s - 16 })
        }
        if self.length[3] != 0 && self.noise.shift & 1 == 0 {
            out += 320 * self.noise.env.volume(self.control[3])
        }
        out
    }
    pub fn tick(&mut self) -> Option<i16> {
        self.sequence();
        if !self.odd {
            for p in &mut self.pulse {
                if p.timer == 0 {
                    p.timer = p.period;
                    p.step = (p.step + 1) & 7
                } else {
                    p.timer -= 1
                }
            }
        }
        self.odd = !self.odd;
        let t = &mut self.tri;
        if t.timer == 0 {
            t.timer = t.period;
            if self.length[2] != 0 && t.linear != 0 {
                t.step = (t.step + 1) & 31
            }
        } else {
            t.timer -= 1
        }
        let n = &mut self.noise;
        if n.timer == 0 {
            n.timer = NOISE[(n.mode & 15) as usize] - 1;
            if n.shift == 0 {
                n.shift = 1
            }
            let tap = if n.mode & 128 != 0 { 6 } else { 1 };
            let feedback = (n.shift ^ (n.shift >> tap)) & 1;
            n.shift = (n.shift >> 1) | (feedback << 14);
        } else {
            n.timer -= 1
        }
        self.phase += 48000;
        if self.phase >= 1789773 {
            self.phase -= 1789773;
            Some(self.mix())
        } else {
            None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn run(a: &mut Apu, n: usize) -> Vec<i16> {
        (0..n).filter_map(|_| a.tick()).collect()
    }
    #[test]
    fn t5_rate() {
        let mut a = Apu::new();
        assert_eq!(run(&mut a, 1789773).len(), 48000);
        assert_eq!(a.phase, 0);
    }
    #[test]
    fn t5_voices() {
        for i in 0..4 {
            let mut a = Apu::new();
            let base = 0x4000 + i * 4;
            a.write(0x4015, 1 << i);
            a.write(base, 0xbf);
            a.write(base + 2, 64);
            a.write(base + 3, 8);
            assert_eq!(a.read_status(), 1 << i);
            let samples = run(&mut a, 24000);
            assert!(samples.windows(2).any(|w| w[0] != w[1]), "voice {i}");
            a.write(0x4015, 16);
            assert_eq!(a.read_status(), 0);
            assert!(run(&mut a, 5000).iter().all(|&x| x == 0));
        }
    }
    #[test]
    fn t5_irq() {
        let mut a = Apu::new();
        run(&mut a, 29827);
        assert!(!a.irq());
        run(&mut a, 3);
        assert!(a.irq());
        assert_eq!(a.read_status(), 64);
        assert_eq!(a.read_status(), 0);
        run(&mut a, 29830);
        a.write(0x4017, 64);
        assert!(!a.irq());
        run(&mut a, 60000);
        assert!(!a.irq());
        a.reset();
        a.write(0x4017, 128);
        run(&mut a, 100000);
        assert_eq!(a.read_status(), 0);
    }
    #[test]
    fn half_clock() {
        let mut a = Apu::new();
        a.write(0x4015, 3);
        for base in [0x4000, 0x4004] {
            a.write(base + 1, 0x89);
            a.write(base + 2, 100);
            a.write(base + 3, 24);
        }
        run(&mut a, 14913);
        assert_eq!(a.pulse[0].period, 49);
        assert_eq!(a.pulse[1].period, 50);
        assert_eq!(a.pulse[0].env.decay, 14);
        assert_eq!(a.length[0], 1);
        run(&mut a, 14917);
        assert_eq!(a.read_status(), 64);
    }
}
