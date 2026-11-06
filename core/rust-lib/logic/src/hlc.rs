//! Hybrid logical clock, 48-bit ms | 16-bit counter in one u64 (architecture 4.1).
//! Pure: the caller passes the wall clock, so tests need no real time. Idea from JZ `hlc.h`.

pub const CTR_BITS: u32 = 16;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hlc(u64);

impl Hlc {
    /// A new stamp for our own event. Always greater than every earlier stamp.
    pub fn tick(&mut self, wall_ms: u64) -> u64 {
        self.0 = self.0.max(wall_ms << CTR_BITS) + 1;
        self.0
    }

    /// Fold in a stamp seen on a received event, so our next stamp sorts after it.
    /// ponytail: no clamp on a far-future remote; the receiver drops those before this.
    pub fn observe(&mut self, remote: u64) {
        self.0 = self.0.max(remote);
    }
}

/// The wall-clock part of a stamp, in ms.
#[must_use]
pub fn ms(hlc: u64) -> u64 {
    hlc >> CTR_BITS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monotonic_when_clock_stalls_or_goes_back() {
        let mut h = Hlc::default();
        let a = h.tick(1000);
        let b = h.tick(1000); // same ms
        let c = h.tick(500); // clock went back
        assert!(a < b && b < c);
        assert_eq!(ms(a), 1000);
        assert!(h.tick(2000) > c);
        assert_eq!(ms(h.tick(2000)), 2000);
    }

    #[test]
    fn observe_pulls_ahead_of_remote() {
        let mut h = Hlc::default();
        let remote = 5000u64 << CTR_BITS | 7;
        h.observe(remote);
        assert!(h.tick(1000) > remote);
        h.observe(1); // an old stamp changes nothing
        assert!(h.tick(1000) > remote);
    }
}
