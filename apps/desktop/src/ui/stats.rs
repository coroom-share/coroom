use coroom_session::remote::QualityLevel;

pub fn number(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}").replace('.', crate::t!("number-decimal"))
}

pub fn ms(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    if value < 100.0 {
        format!("{} ms", number(value, 1))
    } else {
        format!("{} ms", number(value, 0))
    }
}

pub fn p50_p95(p50_us: u64, p95_us: u64) -> String {
    format!(
        "{} / {}",
        ms(p50_us as f64 / 1000.0),
        ms(p95_us as f64 / 1000.0)
    )
}

pub fn kbps(value: f64) -> String {
    if value >= 1000.0 {
        let mbps = value / 1000.0;
        let decimals = if mbps >= 100.0 { 0 } else { 1 };
        format!("{} Mbit/s", number(mbps, decimals))
    } else {
        format!("{} kbit/s", number(value, 0))
    }
}

pub const MS_WIDEST: [&str; 2] = ["88,8 ms", "888 ms"];
pub const KBPS_WIDEST: [&str; 3] = ["888 kbit/s", "88,8 Mbit/s", "888 Mbit/s"];
pub const PERCENT_WIDEST: [&str; 1] = ["88,8 %"];

pub fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub const CLOCK_WIDEST: &str = "8:88";

pub fn elapsed(seconds: u64) -> String {
    if seconds < 3600 {
        clock(seconds)
    } else {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            (seconds / 60) % 60,
            seconds % 60
        )
    }
}

pub fn elapsed_widest(seconds: u64) -> &'static str {
    if seconds < 3600 { "88:88" } else { "88:88:88" }
}

pub fn latency(rtt_ms: f64) -> (String, QualityLevel) {
    let rtt_ms = if rtt_ms.is_finite() {
        rtt_ms.max(0.0)
    } else {
        0.0
    };
    (
        format!("{} ms", number(rtt_ms, 0)),
        QualityLevel::from_rtt_ms(rtt_ms),
    )
}

pub const LATENCY_WIDEST: &str = "888 ms";

pub fn percent(value: f64) -> String {
    crate::t!("number-percent", value = number(value, 1))
}

pub fn bytes(value: u64) -> String {
    let v = value as f64;
    if v >= 1e9 {
        format!("{} GB", number(v / 1e9, 2))
    } else if v >= 1e6 {
        format!("{} MB", number(v / 1e6, 1))
    } else if v >= 1e3 {
        format!("{} kB", number(v / 1e3, 1))
    } else {
        format!("{value} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_in_the_ui_language() {
        let d = crate::t!("number-decimal");
        assert_eq!(ms(12.34), format!("12{d}3 ms"));
        assert_eq!(ms(140.4), "140 ms");
        assert_eq!(ms(f64::NAN), "—");
        assert_eq!(kbps(850.0), "850 kbit/s");
        assert_eq!(kbps(8_400.0), format!("8{d}4 Mbit/s"));
        assert_eq!(kbps(120_000.0), "120 Mbit/s");
        assert_eq!(
            percent(0.25),
            crate::t!("number-percent", value = format!("0{d}2"))
        );
        assert_eq!(bytes(1_500_000), format!("1{d}5 MB"));
        assert_eq!(bytes(8_200_000_000), format!("8{d}20 GB"));
        assert_eq!(p50_p95(3_200, 4_100), format!("3{d}2 ms / 4{d}1 ms"));
        assert_eq!(elapsed(0), "0:00");
        assert_eq!(elapsed(724), "12:04");
        assert_eq!(elapsed(3_723), "1:02:03");
        assert_eq!(elapsed_widest(3_599), "88:88");
        assert_eq!(elapsed_widest(3_600), "88:88:88");
    }

    #[test]
    fn latency_has_one_measure_and_one_scale() {
        assert_eq!(latency(14.2), ("14 ms".to_owned(), QualityLevel::Excellent));
        assert_eq!(latency(61.4).1, QualityLevel::Acceptable);
        assert_eq!(latency(f64::NAN).0, "0 ms");
        assert_eq!(latency(61.4).1, QualityLevel::from_rtt_ms(61.4));
    }
}
