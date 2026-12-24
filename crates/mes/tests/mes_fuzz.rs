//! Panic-hardening regression tests for the MES parser entry points.
//!
//! The web viewer / per-entry inspector feeds ARBITRARY bytes into these
//! parsers; a junk match must never
//! panic. Every fixture is hand-constructed synthetic data and the suite
//! passes with `LEGAIA_DISC_BIN` unset.

use legaia_mes::{is_empty_section, iter_tokens, line_leads};

#[test]
fn empty_and_tiny_inputs_do_not_panic() {
    for len in 0..8 {
        let buf = vec![0u8; len];
        assert!(!is_empty_section(&buf));
        assert!(line_leads(&buf).is_empty());
        // Token iteration over any buffer must terminate without panic.
        let _ = iter_tokens(&buf, 0).count();
    }
}

#[test]
fn iter_tokens_start_past_end_yields_nothing() {
    let buf = [0x21u8, 0x22, 0x00];
    assert_eq!(iter_tokens(&buf, 999).count(), 0);
    assert_eq!(iter_tokens(&buf, buf.len()).count(), 0);
}

#[test]
fn iter_tokens_truncated_two_byte_opcode_at_end() {
    // Lone 2-byte opcode with no arg byte must surface a Truncated token,
    // not read past the buffer.
    for op in [
        0xC1u8, 0xC2, 0xC3, 0xC4, 0xC5, 0xC7, 0xCE, 0xCF, 0xC0, 0x5E, 0xFF,
    ] {
        let buf = [op];
        let toks: Vec<_> = iter_tokens(&buf, 0).collect();
        assert_eq!(toks.len(), 1, "op={op:#x} should yield exactly one token");
    }
}

#[test]
fn random_data_is_panic_free() {
    let mut buf = vec![0u8; 4096];
    let mut x: u32 = 0xDEAD_BEEF;
    for b in buf.iter_mut() {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        *b = (x >> 16) as u8;
    }
    assert!(!is_empty_section(&buf));
    let _ = iter_tokens(&buf, 0).count();
}
