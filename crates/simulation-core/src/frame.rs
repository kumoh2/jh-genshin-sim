use core::fmt;

/// Canonical simulation clock rate.
pub const FRAMES_PER_SECOND: u32 = 60;

/// Integer simulation time measured at 60 frames per second.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Frame(u32);

impl Frame {
    /// The first frame in a simulation.
    pub const ZERO: Self = Self(0);

    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }

    #[must_use]
    pub const fn checked_add(self, frames: u32) -> Option<Self> {
        match self.0.checked_add(frames) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    #[must_use]
    pub const fn saturating_add(self, frames: u32) -> Self {
        Self(self.0.saturating_add(frames))
    }

    #[must_use]
    pub const fn checked_duration_since(self, earlier: Self) -> Option<u32> {
        self.0.checked_sub(earlier.0)
    }
}

impl From<u32> for Frame {
    fn from(value: u32) -> Self {
        Self::new(value)
    }
}

impl fmt::Display for Frame {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "F{:04}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Frame;

    #[test]
    fn checked_duration_rejects_backwards_time() {
        assert_eq!(
            Frame::new(15).checked_duration_since(Frame::new(10)),
            Some(5)
        );
        assert_eq!(Frame::new(10).checked_duration_since(Frame::new(15)), None);
    }

    #[test]
    fn arithmetic_is_checked_or_explicitly_saturating() {
        assert_eq!(Frame::new(10).checked_add(5), Some(Frame::new(15)));
        assert_eq!(Frame::new(u32::MAX).checked_add(1), None);
        assert_eq!(
            Frame::new(u32::MAX - 1).saturating_add(10),
            Frame::new(u32::MAX)
        );
        assert!(Frame::new(9) < Frame::new(10));
    }

    #[test]
    fn display_uses_debug_timeline_format() {
        assert_eq!(Frame::new(17).to_string(), "F0017");
        assert_eq!(Frame::new(10_000).to_string(), "F10000");
    }
}
