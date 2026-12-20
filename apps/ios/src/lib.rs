//! Safety contract for all exported functions: see contracts/nes.h.
//! Handles are exclusively owned by the calling thread.
use nes_core::Machine;
use std::{panic::catch_unwind, ptr, slice};

fn guard(f: impl FnOnce() -> Result<(), i32> + std::panic::UnwindSafe) -> i32 {
    match catch_unwind(f) {
        Ok(Ok(())) => 0,
        Ok(Err(code)) => code,
        Err(payload) => {
            std::mem::forget(payload);
            8
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn nes_load(r: *const u8, n: u32, out: *mut *mut Machine) -> i32 {
    guard(|| {
        if r.is_null() || out.is_null() {
            return Err(6);
        }
        let machine = Machine::load(slice::from_raw_parts(r, n as usize)).map_err(|e| e as i32)?;
        out.write(Box::into_raw(Box::new(machine)));
        Ok(())
    })
}
#[no_mangle]
pub unsafe extern "C" fn nes_destroy(m: *mut Machine) -> i32 {
    guard(|| {
        if m.is_null() {
            return Err(6);
        }
        drop(Box::from_raw(m));
        Ok(())
    })
}
#[no_mangle]
pub unsafe extern "C" fn nes_reset(m: *mut Machine) -> i32 {
    guard(|| {
        m.as_mut().ok_or(6)?.reset();
        Ok(())
    })
}
#[no_mangle]
pub unsafe extern "C" fn nes_set_pad(m: *mut Machine, p: u8, v: u8) -> i32 {
    guard(|| m.as_mut().ok_or(6)?.set_pad(p, v).map_err(|e| e as i32))
}
#[no_mangle]
pub unsafe extern "C" fn nes_run_frame(
    m: *mut Machine,
    f: *mut u64,
    pc: *mut u16,
    op: *mut u8,
) -> i32 {
    guard(|| {
        if f.is_null() || pc.is_null() || op.is_null() {
            return Err(6);
        }
        match m.as_mut().ok_or(6)?.run_frame() {
            Ok(n) => {
                f.write(n);
                Ok(())
            }
            Err(e) => {
                pc.write(e.pc);
                op.write(e.opcode);
                Err(5)
            }
        }
    })
}
unsafe fn copy<T: Copy>(s: &[T], dst: *mut T, cap: u32, n: *mut u32) -> Result<(), i32> {
    if n.is_null() || (dst.is_null() && cap != 0) {
        return Err(6);
    }
    n.write(s.len() as u32);
    if s.len() > cap as usize {
        return Err(7);
    }
    if !s.is_empty() {
        ptr::copy_nonoverlapping(s.as_ptr(), dst, s.len())
    }
    Ok(())
}
#[no_mangle]
pub unsafe extern "C" fn nes_copy_rgba(m: *const Machine, d: *mut u8, c: u32, n: *mut u32) -> i32 {
    guard(|| copy(m.as_ref().ok_or(6)?.rgba(), d, c, n))
}
#[no_mangle]
pub unsafe extern "C" fn nes_copy_pcm(m: *const Machine, d: *mut i16, c: u32, n: *mut u32) -> i32 {
    guard(|| copy(m.as_ref().ok_or(6)?.pcm(), d, c, n))
}
