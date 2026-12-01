use std::fmt;

pub const TYPICAL_PIPELINE_MS: f64 = 25.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QualityLevel {
    Excellent,
    Good,
    Acceptable,
    Poor,
}

impl QualityLevel {
    pub fn from_overhead_ms(overhead_ms: f64) -> Self {
        if overhead_ms <= 40.0 {
            QualityLevel::Excellent
        } else if overhead_ms <= 70.0 {
            QualityLevel::Good
        } else if overhead_ms <= 110.0 {
            QualityLevel::Acceptable
        } else {
            QualityLevel::Poor
        }
    }

    pub fn from_rtt_ms(rtt_ms: f64) -> Self {
        Self::from_overhead_ms(rtt_ms.max(0.0) + TYPICAL_PIPELINE_MS)
    }

    pub const fn label(self) -> &'static str {
        match self {
            QualityLevel::Excellent => "Excellent",
            QualityLevel::Good => "Good",
            QualityLevel::Acceptable => "Acceptable",
            QualityLevel::Poor => "Poor",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            QualityLevel::Excellent => "ideal for shooters, fighting and rhythm games",
            QualityLevel::Good => "ideal for action, platformers and co-op",
            QualityLevel::Acceptable => "fine for strategy, turn-based and casual games",
            QualityLevel::Poor => "the delay will be noticeable: turn-based games work best",
        }
    }
}

impl fmt::Display for QualityLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}
