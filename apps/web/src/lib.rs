use nes_core::{LoadError, Machine};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Console(Machine);

#[wasm_bindgen]
impl Console {
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: &[u8]) -> Result<Console, JsValue> {
        Machine::load(bytes).map(Console).map_err(|e| {
            JsValue::from_str(match e {
                LoadError::Header => "ヘッダー破損",
                LoadError::Unsupported => "非対応形式",
                LoadError::Length => "長さ不一致",
            })
        })
    }
    pub fn reset(&mut self) {
        self.0.reset()
    }
    pub fn frame(&mut self, a: u8, b: u8) -> Result<(), JsValue> {
        for (port, mask) in [(0, a), (1, b)] {
            self.0
                .set_pad(port, mask)
                .map_err(|_| JsValue::from_str("Invalid port"))?;
        }
        self.0.run_frame().map(|_| ()).map_err(|e| {
            JsValue::from_str(&format!("CPU停止 PC={:04X} opcode={:02X}", e.pc, e.opcode))
        })
    }
    pub fn rgba(&self) -> Vec<u8> {
        self.0.rgba().to_vec()
    }
    pub fn pcm(&self) -> Vec<i16> {
        self.0.pcm().to_vec()
    }
}
