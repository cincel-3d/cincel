//! Counts where painted samples took their color from, for the export report.

use crate::projector::Source;

#[derive(Debug, Clone, Copy, Default)]
pub struct Tally {
    drawn: usize,
    borrowed: usize,
    hidden: usize,
}

impl Tally {
    pub fn add(&mut self, source: Source) {
        match source {
            Source::Drawn => self.drawn += 1,
            Source::Borrowed => self.borrowed += 1,
            Source::Hidden => self.hidden += 1,
        }
    }

    /// Share of the visible surface (not hidden) painted only from an opposite view.
    pub fn borrowed_share(&self) -> f64 {
        self.borrowed as f64 / (self.drawn + self.borrowed).max(1) as f64
    }

    /// Share of the whole surface no view sees.
    pub fn hidden_share(&self) -> f64 {
        self.hidden as f64 / (self.drawn + self.borrowed + self.hidden).max(1) as f64
    }
}
