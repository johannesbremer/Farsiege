//! Test-only Wasm adapter. Node validates the logical packet and independently
//! reconstructs the roster. No JSON conversion is linked into the shipped room.
use rift_arena::wire;
use std::cell::RefCell;

thread_local! {
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve(len: usize) -> *mut u8 {
    assert!(len <= wire::MAX_BYTES);
    BUFFER.with_borrow_mut(|bytes| {
        bytes.resize(len, 0);
        bytes.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn unpack() -> *const u8 {
    BUFFER.with_borrow_mut(|bytes| {
        let mut raw = Vec::new();
        wire::inflate(bytes, &mut raw).unwrap();
        let packet = wire::Packet::read(&raw).unwrap();
        bytes.clear();
        serde_json::to_writer(&mut *bytes, &packet).unwrap();
        bytes.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn size() -> usize {
    BUFFER.with_borrow(Vec::len)
}
