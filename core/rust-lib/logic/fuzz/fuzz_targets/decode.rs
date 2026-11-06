#![no_main]
use cairn_logic::{event::decode, wire::Wire};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = decode(data);
    if let Ok(Wire::Event(b)) = Wire::decode(data) {
        let _ = decode(&b);
    }
});
