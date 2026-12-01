//! Wall-clock time and seeds, on every target.

pub fn seed() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos() as u64)
            .unwrap_or(41)
    }
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() as u64) ^ ((js_sys::Math::random() * u32::MAX as f64) as u64)
    }
}

pub fn now_ms() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now() as u64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
}

/// Counts activations that follow each other closely.
#[derive(Default)]
pub struct TapCounter {
    count: u8,
    last_ms: u64,
}

impl TapCounter {
    const TAPS: u8 = 3;
    const WINDOW_MS: u64 = 1200;

    /// Record a tap. Returns `true` on the last one of a series.
    pub fn tap(&mut self, now_ms: u64) -> bool {
        let follows = now_ms.saturating_sub(self.last_ms) <= Self::WINDOW_MS;
        self.count = if follows { self.count + 1 } else { 1 };
        self.last_ms = now_ms;
        let complete = self.count >= Self::TAPS;
        if complete {
            self.reset();
        }
        complete
    }

    pub fn reset(&mut self) {
        self.count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_taps_in_time_complete_a_series() {
        let mut taps = TapCounter::default();
        assert_eq!(
            [10, 1200, 2400].map(|t| taps.tap(5000 + t)),
            [false, false, true]
        );
        assert!(!taps.tap(7500), "a new series starts");
        assert!(!taps.tap(9000), "too late");
        assert!(!taps.tap(9100));
        assert!(taps.tap(9200));
    }
}
