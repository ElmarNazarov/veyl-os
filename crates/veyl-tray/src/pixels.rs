//! From the picture of an X11 window to the one of a StatusNotifierItem.

/// X11 gives 32-bit pixels as B, G, R, A (or an unused byte at depth 24) in memory;
/// a StatusNotifierItem wants A, R, G, B. A window without alpha is opaque.
pub fn argb(data: &[u8], depth: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for px in data.as_chunks::<4>().0 {
        let alpha = if depth == 32 { px[3] } else { 0xff };
        out.extend_from_slice(&[alpha, px[2], px[1], px[0]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::argb;

    #[test]
    fn reorders_to_argb_and_keeps_alpha_only_with_32_bits() {
        let bgra = [0x10, 0x20, 0x30, 0x80];
        assert_eq!(argb(&bgra, 32), vec![0x80, 0x30, 0x20, 0x10]);
        assert_eq!(argb(&bgra, 24), vec![0xff, 0x30, 0x20, 0x10]);
    }
}
