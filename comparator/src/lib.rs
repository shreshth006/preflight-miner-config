//! Telegraph V2 comparator module: scores a miner's value against the epoch's
//! reference value with the network's reference rule, in basis points.
//!
//! Codes: 0 Exact, 1 AbsTol, 2 RelTol, 3 PassFail (= Exact); any other code is
//! Exact. AbsTol error is |miner - truth|; RelTol error is |miner - truth| x
//! 10000 / |truth|, in 128-bit arithmetic. The score is 10000 x (2 tol - err)
//! / (2 tol), integer division, reaching 0 at err >= 2 tol. A tolerance of 0
//! or less allows only an exact match. Multiplications saturate.
#![cfg_attr(target_arch = "wasm32", no_std)]

const FULL: i128 = 10_000;

/// The reference rule. `code` is read as a 32-bit integer.
pub fn score(truth: i64, miner: i64, code: i64, tolerance: i64) -> i64 {
    let exact = if miner == truth { FULL as i64 } else { 0 };
    let code = code as i32;
    if !(code == 1 || code == 2) || tolerance <= 0 {
        return exact;
    }
    let diff = (miner as i128 - truth as i128).abs();
    let error: i128 = if code == 1 {
        diff
    } else {
        // truth is never 0 per the node; guard anyway so the module cannot trap.
        let t = (truth as i128).abs();
        if t == 0 {
            return exact;
        }
        diff.saturating_mul(FULL) / t
    };
    let window = (tolerance as i128).saturating_mul(2);
    if error >= window {
        return 0;
    }
    (FULL.saturating_mul(window - error) / window) as i64
}

#[cfg(all(target_arch = "wasm32", feature = "family"))]
mod family {
    const NAME: &str = env!("PREFLIGHT_FAMILY");
    const fn padded() -> [u8; 64] {
        let src = NAME.as_bytes();
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < src.len() && i < 64 {
            out[i] = src[i];
            i += 1;
        }
        out
    }
    #[used]
    #[link_section = "preflight.family"]
    static FAMILY: [u8; 64] = padded();
}

#[cfg(target_arch = "wasm32")]
mod abi {
    use core::ptr::addr_of_mut;

    // The node only ever writes the 16-byte spec; a small fixed arena with a
    // wrapping bump pointer is enough and keeps the module free of imports.
    const ARENA: usize = 64 * 1024;
    static mut HEAP: [u8; ARENA] = [0; ARENA];
    static mut NEXT: usize = 0;

    #[no_mangle]
    pub extern "C" fn imw_alloc(size: i32) -> i32 {
        if size <= 0 || size as usize > ARENA {
            return 0;
        }
        let size = (size as usize + 7) & !7;
        unsafe {
            if NEXT + size > ARENA {
                NEXT = 0;
            }
            let ptr = (addr_of_mut!(HEAP) as *mut u8).add(NEXT);
            NEXT += size;
            ptr as i32
        }
    }

    #[no_mangle]
    pub extern "C" fn imw_free(_ptr: i32, _size: i32) {}

    #[no_mangle]
    pub extern "C" fn imw_score_deterministic(truth: i64, miner: i64, spec_ptr: i32) -> i64 {
        if spec_ptr <= 0 {
            return -1;
        }
        let p = spec_ptr as *const u8;
        let read = |offset: usize| unsafe {
            let mut b = [0u8; 8];
            core::ptr::copy_nonoverlapping(p.add(offset), b.as_mut_ptr(), 8);
            i64::from_le_bytes(b)
        };
        super::score(truth, miner, read(0), read(8))
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        core::arch::wasm32::unreachable()
    }
}

#[cfg(test)]
mod tests {
    use super::score;

    /// An independent statement of the documented rule, in floating point
    /// with explicit flooring, to check the integer implementation against.
    fn reference(truth: i64, miner: i64, code: i64, tol: i64) -> i64 {
        let code = code as i32;
        if !(code == 1 || code == 2) || tol <= 0 {
            return if miner == truth { 10_000 } else { 0 };
        }
        let diff = (miner as i128 - truth as i128).unsigned_abs();
        let err = if code == 1 { diff } else { diff * 10_000 / (truth as i128).unsigned_abs() };
        let w = 2 * tol as u128;
        if err >= w { 0 } else { (10_000 * (w - err) / w) as i64 }
    }

    #[test]
    fn matches_the_reference_rule_across_the_documented_battery() {
        let truths: [i64; 9] = [1, 7, 1_000, 123_456_789, 1_000_000_000_000, 1_000_000_000_000_000_000, -1, -50_000, -1_000_000_000_000_000_000];
        let tols: [i64; 6] = [0, -5, 1, 50, 300, 10_000];
        let mut n = 0;
        for code in [0i64, 1, 2, 3, 7, -1, (1i64 << 32) | 2] {
            for &t in &truths {
                for &tol in &tols {
                    let span = if code as i32 == 2 { (t as i128).abs() * tol.max(1) as i128 / 10_000 } else { tol.max(1) as i128 };
                    let span = span.clamp(1, i64::MAX as i128 / 4) as i64;
                    for d in [0, 1, -1, span, -span, 2 * span, -2 * span, 2 * span - 1, -(2 * span - 1), 3 * span] {
                        let m = t.saturating_add(d);
                        assert_eq!(score(t, m, code, tol), reference(t, m, code, tol), "t={t} m={m} code={code} tol={tol}");
                        let s = score(t, m, code, tol);
                        assert!((0..=10_000).contains(&s));
                        n += 1;
                    }
                }
            }
        }
        assert!(n > 2_000);
    }

    #[test]
    fn worked_examples() {
        assert_eq!(score(100, 100, 0, 0), 10_000);
        assert_eq!(score(100, 101, 0, 50), 0);
        assert_eq!(score(100, 101, 1, 2), 7_500); // err 1 of window 4
        assert_eq!(score(100, 104, 1, 2), 0);
        assert_eq!(score(10_000, 10_050, 2, 50), 5_000); // 50 bps of a 100 bps window
        assert_eq!(score(i64::MAX, i64::MIN, 2, 50), 0); // no overflow
        assert_eq!(score(1_000_000_000_000_000_000, 1_000_000_000_000_000_001, 2, 1), 10_000);
        assert_eq!(score(5, 5, 9, 100), 10_000); // unknown code is Exact
        assert_eq!(score(5, 6, 1, 0), 0); // zero tolerance is exact-only
    }
}
