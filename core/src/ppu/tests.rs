use super::*;
const CHR: [u8; 8192] = [0; 8192];
#[test]
fn t4_frames() {
    for mask in [0, 8, 16, 24] {
        let mut p = Ppu::new(false);
        let mut l = Lines::default();
        p.write(0x2000, 128, &mut l);
        p.write(0x2001, mask, &mut l);
        for odd in [false, true] {
            let total = 89342 - usize::from(odd && mask != 0);
            for n in 0..total {
                let edge = n == 241 * 341 + 1;
                assert_eq!(p.tick(&CHR, &mut l), edge);
                assert_eq!(l.nmi_pending, edge);
                if edge {
                    assert_eq!(p.read(0x2002, &CHR) & 128, 128);
                    assert_eq!(p.read(0x2002, &CHR) & 128, 0);
                    assert!(l.nmi_pending);
                    l.nmi_pending = false;
                }
            }
            assert_eq!((p.line, p.dot, p.odd), (0, 0, !odd));
        }
    }
}
fn address(p: &mut Ppu, l: &mut Lines, a: u16) {
    for byte in a.to_be_bytes() {
        p.write(6, byte, l)
    }
}
#[test]
fn t4_aliases() {
    for vertical in [false, true] {
        let mut p = Ppu::new(vertical);
        let mut l = Lines::default();
        for i in 0..4 {
            address(&mut p, &mut l, 0x2000 + i * 1024);
            p.write(7, i as u8, &mut l);
        }
        for i in 0..4 {
            address(&mut p, &mut l, 0x3000 + i * 1024);
            p.read(7, &CHR);
            assert_eq!(
                p.read(7, &CHR),
                if vertical { [2, 3, 2, 3] } else { [1, 1, 3, 3] }[i as usize]
            );
        }
        address(&mut p, &mut l, 0x3f30);
        p.write(7, 42, &mut l);
        address(&mut p, &mut l, 0x3f00);
        assert_eq!(p.read(7, &CHR), 42);
    }
}
#[test]
fn late_enable() {
    let mut p = Ppu::new(false);
    let mut l = Lines::default();
    while !p.tick(&CHR, &mut l) {}
    assert!(!l.nmi_pending);
    p.write(0, 128, &mut l);
    assert!(l.nmi_pending);
    l.nmi_pending = false;
    p.write(0, 128, &mut l);
    assert!(!l.nmi_pending);
    while (p.line, p.dot) != (261, 2) {
        p.tick(&CHR, &mut l);
    }
    assert_eq!(p.read(2, &CHR) & 128, 0);
}
#[test]
fn overlap() {
    for behind in [false, true] {
        let mut p = Ppu::new(false);
        let mut l = Lines::default();
        let mut chr = CHR;
        chr[..8].fill(255);
        p.palette[1] = 1;
        p.palette[17] = 32;
        p.oam[2] = if behind { 32 } else { 0 };
        p.oam[3] = 10;
        p.write(1, 30, &mut l);
        while (p.line, p.dot) != (1, 11) {
            p.tick(&chr, &mut l);
        }
        assert_eq!(p.status & 64, 0);
        p.tick(&chr, &mut l);
        assert_ne!(p.status & 64, 0);
        let i = (256 + 10) * 4;
        assert_eq!(&p.rgba()[i..i + 4], &[0, 0, 0, 255]);
        while !p.tick(&chr, &mut l) {}
        assert_eq!(
            &p.rgba()[i..i + 4],
            if behind {
                &[0, 30, 116, 255]
            } else {
                &[236, 238, 236, 255]
            }
        );
    }
}
