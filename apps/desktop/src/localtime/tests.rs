use super::*;

const SUMMER: i64 = 1_782_907_200;
const WINTER: i64 = 1_768_478_400;

#[test]
fn civil_dates_round_trip() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2026, 7, 1) * 86_400 + 12 * 3600, SUMMER);
    assert_eq!(days_from_civil(2026, 1, 15) * 86_400 + 12 * 3600, WINTER);
    for days in [-800_000, -1, 0, 59, 365, 20_000, 2_000_000] {
        let year = year_of(days);
        assert!(days_from_civil(year, 1, 1) <= days, "{days}");
        assert!(days < days_from_civil(year + 1, 1, 1), "{days}");
    }
}

#[test]
fn stamps_name_a_file_by_its_local_date_and_time() {
    assert_eq!(stamp(SUMMER, 0), "20260701-120000");
    assert_eq!(stamp(SUMMER, 13 * 3600), "20260702-010000");
    assert_eq!(stamp(WINTER, -13 * 3600), "20260114-230000");
    assert_eq!(stamp(-1, 0), "19691231-235959");
    let leap = days_from_civil(2028, 2, 29) * 86_400;
    assert_eq!(stamp(leap, 61), "20280229-000101");
}

#[test]
fn posix_rules_give_summer_and_winter_time() {
    let europe = PosixTz::parse("CET-1CEST,M3.5.0,M10.5.0/3").expect("regla");
    assert_eq!(europe.offset(SUMMER), 2 * 3600);
    assert_eq!(europe.offset(WINTER), 3600);
    let march = days_from_civil(2026, 3, 29) * 86_400 + 3600;
    assert_eq!(europe.offset(march - 1), 3600);
    assert_eq!(europe.offset(march), 7200);
    let october = days_from_civil(2026, 10, 25) * 86_400 + 3600;
    assert_eq!(europe.offset(october - 1), 7200);
    assert_eq!(europe.offset(october), 3600);
    let south = PosixTz::parse("<-04>4<-03>,M9.1.6/24,M4.1.6/24").expect("regla");
    assert_eq!(south.offset(WINTER), -3 * 3600);
    assert_eq!(south.offset(SUMMER), -4 * 3600);
    let fixed = PosixTz::parse("<-03>3").expect("regla");
    assert_eq!(
        (fixed.offset(SUMMER), fixed.offset(WINTER)),
        (-3 * 3600, -3 * 3600)
    );
    assert_eq!(PosixTz::parse("UTC0").expect("utc").offset(SUMMER), 0);
    assert_eq!(
        PosixTz::parse("IST-5:30")
            .expect("half an hour")
            .offset(SUMMER),
        5 * 3600 + 1800
    );
    let us = PosixTz::parse("EST5EDT").expect("default rules");
    assert_eq!(
        (us.offset(SUMMER), us.offset(WINTER)),
        (-4 * 3600, -5 * 3600)
    );
    for bad in ["", "Europe/Madrid", "X1", "CET-1CEST,M13.1.0,M10.5.0"] {
        assert_eq!(PosixTz::parse(bad), None, "{bad}");
    }
}

fn tzif(footer: &str) -> Vec<u8> {
    let header = |timecnt: u32, typecnt: u32, charcnt: u32| {
        let mut out = b"TZif2".to_vec();
        out.extend_from_slice(&[0; 15]);
        for count in [0, 0, 0, timecnt, typecnt, charcnt] {
            out.extend_from_slice(&u32::to_be_bytes(count));
        }
        out
    };
    let types = |out: &mut Vec<u8>| {
        for (offset, dst, idx) in [(3600i32, 0u8, 0u8), (7200, 1, 4)] {
            out.extend_from_slice(&offset.to_be_bytes());
            out.extend_from_slice(&[dst, idx]);
        }
        out.extend_from_slice(b"CET\0CEST\0");
    };
    let transition: i64 = 946_684_800;
    let mut out = header(1, 2, 9);
    out.extend_from_slice(&(transition as i32).to_be_bytes());
    out.push(1);
    types(&mut out);
    out.extend(header(1, 2, 9));
    out.extend_from_slice(&transition.to_be_bytes());
    out.push(1);
    types(&mut out);
    out.extend_from_slice(format!("\n{footer}\n").as_bytes());
    out
}

#[test]
fn tzif_files_use_transitions_and_then_the_footer() {
    let file = tzif("CET-1CEST,M3.5.0,M10.5.0/3");
    assert_eq!(tzif_offset(&file, 0), Some(3600), "before: the first type");
    assert_eq!(tzif_offset(&file, 946_684_800 - 1), Some(3600));
    assert_eq!(tzif_offset(&file, SUMMER), Some(7200), "after: the footer");
    assert_eq!(tzif_offset(&file, WINTER), Some(3600));
    assert_eq!(tzif_offset(&tzif(""), WINTER), Some(7200));
    assert_eq!(tzif_offset(b"not TZif", 0), None);
    assert_eq!(tzif_offset(&file[..60], 0), None, "truncado");
}

#[test]
fn clocks_print_hours_and_minutes() {
    assert_eq!(hhmm(SUMMER, 7200), "14:00");
    assert_eq!(hhmm(SUMMER + 59, -3 * 3600), "09:00");
    assert_eq!(hhmm(WINTER - 12 * 3600 - 60, 0), "23:59");
    assert_eq!(clock_hhmm(0).len(), 5);
}
