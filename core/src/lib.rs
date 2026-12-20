mod apu;
mod bus;
mod cart;
mod cpu;
mod machine;
mod pads;
mod ppu;
pub use machine::*;

/// One CPU cycle. DMA substitutes its own access while the CPU stalls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read(u16),
    Write(u16, u8),
}
#[derive(Default, Debug)]
pub struct Lines {
    pub nmi_pending: bool,
    pub irq_level: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Bus,
    Apu,
    Ppu0,
    Ppu1,
    Ppu2,
}
