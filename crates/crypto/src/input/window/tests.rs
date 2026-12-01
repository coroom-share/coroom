use super::*;

#[test]
fn the_window_survives_large_jumps() {
    let mut window = ReplayWindow::default();
    for seq in [0u64, 1, 2, 70, 69, 200, 455, 456] {
        window.check(seq).unwrap();
        window.mark(seq);
    }
    for seq in [455u64, 456] {
        assert_eq!(window.check(seq), Err(InputCryptoError::Replayed(seq)));
    }
    assert_eq!(window.check(200), Err(InputCryptoError::TooOld(200)));
    assert_eq!(window.check(70), Err(InputCryptoError::TooOld(70)));
    assert!(window.check(201).is_ok());
    window.mark(10_000);
    assert!(window.check(9_999).is_ok());
    assert_eq!(window.check(456), Err(InputCryptoError::TooOld(456)));
}

#[test]
fn the_window_matches_a_naive_model() {
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        state >> 33
    };
    let mut window = ReplayWindow::default();
    let mut seen = std::collections::BTreeSet::new();
    let mut highest: Option<u64> = None;
    let mut cursor = 1_000u64;
    for _ in 0..20_000 {
        let step = next() % 400;
        cursor = if next() % 3 == 0 {
            cursor.saturating_sub(step)
        } else {
            cursor + step / 4
        };
        let expected = match highest {
            Some(h) if cursor <= h && h - cursor >= REPLAY_WINDOW => {
                Err(InputCryptoError::TooOld(cursor))
            }
            _ if seen.contains(&cursor) => Err(InputCryptoError::Replayed(cursor)),
            _ => Ok(()),
        };
        assert_eq!(window.check(cursor), expected, "sequence {cursor}");
        if expected.is_ok() {
            window.mark(cursor);
            seen.insert(cursor);
            highest = Some(highest.map_or(cursor, |h| h.max(cursor)));
        }
    }
}
