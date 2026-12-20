use jni::{
    objects::{JByteArray, JByteBuffer, JClass},
    JNIEnv,
};
use nes_core::{Machine, RGBA_LEN};
use std::panic::{catch_unwind, AssertUnwindSafe};

#[no_mangle]
pub extern "system" fn Java_dev_nes_Core_load(env: JNIEnv, _: JClass, rom: JByteArray) -> i64 {
    catch_unwind(AssertUnwindSafe(|| {
        let Ok(bytes) = env.convert_byte_array(rom) else {
            return -6;
        };
        match Machine::load(&bytes) {
            Ok(m) => Box::into_raw(Box::new(m)) as i64,
            Err(e) => -(e as i64),
        }
    }))
    .unwrap_or(-6)
}

// Only the owning thread passes a live handle and disjoint direct buffers.
#[no_mangle]
pub unsafe extern "system" fn Java_dev_nes_Core_frame(
    env: JNIEnv,
    _: JClass,
    h: i64,
    a: i32,
    b: i32,
    v: JByteBuffer,
    p: JByteBuffer,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let Some(m) = (h as *mut Machine).as_mut() else {
            return -6;
        };
        let (Ok(video), Ok(audio)) = (
            env.get_direct_buffer_address(&v),
            env.get_direct_buffer_address(&p),
        ) else {
            return -6;
        };
        if env.get_direct_buffer_capacity(&v).unwrap_or(0) < RGBA_LEN {
            return -6;
        }
        if !(0..256).contains(&a) || !(0..256).contains(&b) {
            return -4;
        }
        m.set_pad(0, a as u8).unwrap();
        m.set_pad(1, b as u8).unwrap();
        if let Err(f) = m.run_frame() {
            return -(0x1000000 | (f.pc as i32) << 8 | f.opcode as i32);
        }
        let n = m.pcm().len() * 2;
        if env.get_direct_buffer_capacity(&p).unwrap_or(0) < n {
            return -6;
        }
        std::ptr::copy_nonoverlapping(m.rgba().as_ptr(), video, RGBA_LEN);
        std::ptr::copy_nonoverlapping(m.pcm().as_ptr().cast(), audio, n);
        n as i32
    }))
    .unwrap_or(-6)
}
#[no_mangle]
pub unsafe extern "system" fn Java_dev_nes_Core_free(_: JNIEnv, _: JClass, h: i64) {
    if h != 0 {
        let _ = catch_unwind(|| drop(Box::from_raw(h as *mut Machine)));
    }
}
