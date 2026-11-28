//! The page's view of the kernel: five fixed `extern "C"` exports over two byte buffers in linear memory.
//!
//! * `dx_abi()` the layout version of the exports and the value encoding;
//! * `dx_kinds()` the hash of the kind table ([`crate::table_hash`]);
//! * `dx_input(len)` an input buffer of at least `len` bytes (it only ever grows); returns its address;
//! * `dx_decide(kind_index, len)` decides for the kind at that index over the `len`-byte request in the input buffer and
//!   returns the answer's length, or `u32::MAX` when the kind or the request cannot be read;
//! * `dx_output()` the address of the last answer.
//!
//! The export count never grows with a behaviour: a kind is an index into the generated table, dispatched by
//! [`crate::decide`]. Both buffers live until the next call; the memory may grow during a call, so the page takes a
//! fresh view of it each time. The module keeps no state between calls but these two buffers.

#![allow(
    unsafe_code,
    reason = "`#[no_mangle]` is how a `wasm32-unknown-unknown` module exports an `extern \"C\"` item, and no unsafe block exists"
)]

use std::cell::RefCell;

/// The layout version of the exports and the value encoding; the page refuses a kernel that differs.
const ABI: u32 = 2;
/// The length a decision call returns when it has no answer; the page stands down and tells Rust.
const NONE: u32 = u32::MAX;

// The relations the exports rely on: a version is never the none value, a length handed over as `u32` widens to
// `usize` without loss, and every kind index (`kind_index as usize`) stays below the none value.
const _: () = assert!(ABI >= 1 && ABI != NONE);
const _: () = assert!(NONE == u32::MAX);
const _: () = assert!(usize::BITS >= u32::BITS);
const _: () = assert!(crate::kinds::KINDS.len() < NONE as usize);

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// The ABI version.
#[no_mangle]
pub extern "C" fn dx_abi() -> u32 {
    // the version's invariants are the const assertions above: it is at least 1 and never the none value
    ABI
}

/// The hash of the kind table this module was built with.
#[no_mangle]
pub extern "C" fn dx_kinds() -> u32 {
    // a module with no kind has nothing for the page's table check to compare
    debug_assert!(!crate::KINDS.is_empty());
    crate::table_hash()
}

/// An input buffer of at least `len` bytes for the next request; returns its address.
#[no_mangle]
pub extern "C" fn dx_input(len: u32) -> *mut u8 {
    INPUT.with_borrow_mut(|buffer| {
        if buffer.len() < len as usize {
            buffer.resize(len as usize, 0);
        }
        // the buffer holds the request the caller is about to write
        debug_assert!(buffer.len() >= len as usize);
        buffer.as_mut_ptr()
    })
}

/// The address of the last answer.
#[no_mangle]
pub extern "C" fn dx_output() -> *const u8 {
    OUTPUT.with_borrow(|buffer| {
        // the buffer holds the last answer, whose length `dx_decide` returned, so it is never the none value
        debug_assert!(buffer.len() < NONE as usize);
        buffer.as_ptr()
    })
}

/// Decides for the kind at `kind_index` over the `len`-byte request in the input buffer; returns the answer's length.
#[no_mangle]
pub extern "C" fn dx_decide(kind_index: u32, len: u32) -> u32 {
    let answer = INPUT.with_borrow(|buffer| {
        buffer
            .get(..len as usize)
            .and_then(|request| crate::decide(kind_index as usize, request))
    });
    let length = match answer {
        Some(bytes) => OUTPUT.with_borrow_mut(|out| {
            *out = bytes;
            out.len() as u32
        }),
        None => NONE,
    };
    // a kind index past the table has no answer; an answer is an encoded value (at least its tag byte) whose length is
    // not the none value and is the length of the output buffer
    debug_assert!((kind_index as usize) < crate::KINDS.len() || length == NONE);
    debug_assert!(
        length == NONE || (length >= 1 && OUTPUT.with_borrow(|out| out.len() == length as usize))
    );
    length
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Value;

    fn obj(pairs: &[(&str, Value)]) -> Value {
        Value::Obj(
            pairs
                .iter()
                .map(|(k, v)| ((*k).into(), v.clone()))
                .collect(),
        )
    }

    /// A readable request for the `fixture` kind (index 0).
    fn fixture_request() -> Vec<u8> {
        let text = |s: &str| Value::Str(s.into());
        let request = Value::Arr(vec![
            obj(&[
                ("event", text("click")),
                ("attr", text("data-x")),
                ("value", text("y")),
                ("cancel", Value::Bool(true)),
                ("focus", Value::Bool(false)),
            ]),
            Value::Null,
            obj(&[("data-dx-fixture-block", Value::Null)]),
            obj(&[("type", text("click"))]),
        ]);
        let mut bytes = Vec::new();
        request.encode(&mut bytes);
        bytes
    }

    fn load(bytes: &[u8]) {
        let at = dx_input(bytes.len() as u32);
        // SAFETY: `dx_input` returned a buffer of at least `bytes.len()` bytes that nothing else touches
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at, bytes.len()) };
    }

    #[test]
    fn the_abi_and_the_kind_hash_are_the_constants() {
        assert_eq!(dx_abi(), ABI);
        assert_eq!(dx_kinds(), crate::table_hash());
    }

    #[test]
    fn the_input_buffer_only_grows_and_keeps_its_address_for_a_smaller_request() {
        let first = dx_input(64);
        assert!(!first.is_null());
        assert_eq!(dx_input(8), first);
        INPUT.with_borrow(|buffer| assert!(buffer.len() >= 64));
    }

    #[test]
    fn a_readable_request_is_answered_through_the_two_buffers() {
        let request = fixture_request();
        load(&request);
        let length = dx_decide(0, request.len() as u32);
        assert!(length >= 1 && length != NONE);
        let answer = OUTPUT.with_borrow(|out| out.clone());
        assert_eq!(answer.len(), length as usize);
        assert_eq!(
            OUTPUT.with_borrow(|out| out.as_ptr()),
            dx_output(),
            "the output address is the buffer's"
        );
        assert!(matches!(Value::decode(&answer), Some(Value::Obj(_))));
    }

    #[test]
    fn an_unknown_kind_or_an_unreadable_request_has_no_answer() {
        let request = fixture_request();
        load(&request);
        assert_eq!(
            dx_decide(crate::KINDS.len() as u32, request.len() as u32),
            NONE
        );
        assert_eq!(dx_decide(u32::MAX, request.len() as u32), NONE);
        // a length past the input buffer
        let past = INPUT.with_borrow(|buffer| buffer.len()) as u32 + 1;
        assert_eq!(dx_decide(0, past), NONE);
        // a request that is not an encoded array
        load(&[0]);
        assert_eq!(dx_decide(0, 1), NONE);
    }
}
