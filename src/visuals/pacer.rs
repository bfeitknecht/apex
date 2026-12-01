//! Adjustable simulation speed: wall-clock time in, whole steps out.

/// Milliseconds per step.
#[derive(Clone, Copy, Debug)]
pub struct Speeds {
    pub default: u64,
    pub fastest: u64,
    pub slowest: u64,
}

#[derive(Clone, Debug)]
pub struct Pacer {
    speeds: Speeds,
    period_ms: u64,
    elapsed_ms: u64,
    paused: bool,
}

impl Pacer {
    pub const fn new(speeds: Speeds) -> Self {
        Self {
            speeds,
            period_ms: speeds.default,
            elapsed_ms: 0,
            paused: false,
        }
    }

    pub fn period_ms(&self) -> u64 {
        self.period_ms
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn slower(&mut self) {
        self.period_ms = (self.period_ms * 2).min(self.speeds.slowest);
    }

    pub fn faster(&mut self) {
        self.period_ms = (self.period_ms / 2).max(self.speeds.fastest);
    }

    pub fn reset_speed(&mut self) {
        self.period_ms = self.speeds.default;
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.reset_clock();
    }

    /// Discard accumulated time, so a hidden visual does not jump ahead.
    pub fn reset_clock(&mut self) {
        self.elapsed_ms = 0;
    }

    /// Steps due after `elapsed_ms` more milliseconds. At most `max_backlog_ms`
    /// is caught up, so a suspended tab does not stall the next frame.
    pub fn steps(&mut self, elapsed_ms: u64, max_backlog_ms: u64) -> u64 {
        if self.paused {
            return 0;
        }
        self.elapsed_ms = self
            .elapsed_ms
            .saturating_add(elapsed_ms)
            .min(max_backlog_ms);
        let steps = self.elapsed_ms / self.period_ms;
        self.elapsed_ms %= self.period_ms;
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEEDS: Speeds = Speeds {
        default: 16,
        fastest: 4,
        slowest: 64,
    };

    #[test]
    fn speed_stays_in_range() {
        let mut pacer = Pacer::new(SPEEDS);
        (0..9).for_each(|_| pacer.faster());
        assert_eq!(pacer.period_ms(), 4);
        (0..9).for_each(|_| pacer.slower());
        assert_eq!(pacer.period_ms(), 64);
        pacer.reset_speed();
        assert_eq!(pacer.period_ms(), 16);
    }

    #[test]
    fn steps_carry_the_remainder_and_cap_the_backlog() {
        let mut pacer = Pacer::new(SPEEDS);
        assert_eq!(pacer.steps(20, 1000), 1);
        assert_eq!(pacer.steps(12, 1000), 1);
        assert_eq!(pacer.steps(1_000_000, 64), 4);
    }

    #[test]
    fn a_pause_drops_accumulated_time() {
        let mut pacer = Pacer::new(SPEEDS);
        pacer.steps(15, 1000);
        pacer.toggle_pause();
        assert_eq!(pacer.steps(100, 1000), 0);
        pacer.toggle_pause();
        assert_eq!(pacer.steps(15, 1000), 0);
    }
}
