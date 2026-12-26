//! Arbitrary bytes into sealed-capture opening; seal/open round trips and bit flips must hold.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    assert!(
        wa_vault::fuzzing::open_inbox(data),
        "sealed inbox invariant broken"
    );
});
