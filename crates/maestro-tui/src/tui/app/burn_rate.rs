//! Burn-rate ring (#1497): one `(time, total spend)` sample per `sync_state`.
//! The Cost view reads it for a rate; it has no per-turn ledger behind it.

use std::collections::VecDeque;
use std::time::Instant;

/// Oldest samples drop off once the ring is full.
const CAPACITY: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BurnSample {
    pub at: Instant,
    pub total_usd: f64,
}

#[derive(Debug, Default)]
pub struct BurnRing {
    samples: VecDeque<BurnSample>,
}

impl BurnRing {
    pub fn record(&mut self, at: Instant, total_usd: f64) {
        if self.samples.len() == CAPACITY {
            self.samples.pop_front();
        }
        self.samples.push_back(BurnSample { at, total_usd });
    }

    pub fn samples(&self) -> &VecDeque<BurnSample> {
        &self.samples
    }
}
