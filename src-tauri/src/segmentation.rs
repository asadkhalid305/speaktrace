//! Timing rules only: no microphone access or speaker classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment { pub started_ms: u64, pub ended_ms: u64 }

#[cfg(test)]
pub struct Segmenter {
    silence_ms: u64,
    max_segment_ms: u64,
    start: Option<u64>,
    last_voice: Option<u64>,
    last_observation: Option<u64>,
}
#[cfg(test)]
impl Segmenter {
    pub fn new(silence_ms: u64, max_segment_ms: u64) -> Result<Self, &'static str> {
        if silence_ms == 0 || max_segment_ms == 0 { return Err("Segment timing must be greater than zero."); }
        Ok(Self { silence_ms, max_segment_ms, start: None, last_voice: None, last_observation: None })
    }
    /// Ordered, monotonic milliseconds from the start of a capture run.
    pub fn observe(&mut self, time_ms: u64, voice: bool) -> Result<Option<Segment>, &'static str> {
        if self.last_observation.is_some_and(|last| time_ms < last) { return Err("Activity observations must be ordered."); }
        self.last_observation = Some(time_ms);
        let mut completed = None;
        if let (Some(start), Some(last_voice)) = (self.start, self.last_voice) {
            if time_ms.saturating_sub(last_voice) >= self.silence_ms || time_ms.saturating_sub(start) >= self.max_segment_ms { completed = self.finish(); }
        }
        if voice {
            if self.start.is_none() { self.start = Some(time_ms); }
            self.last_voice = Some(time_ms);
        }
        Ok(completed)
    }
    pub fn finish(&mut self) -> Option<Segment> {
        match (self.start.take(), self.last_voice.take()) {
            (Some(started_ms), Some(ended_ms)) => Some(Segment { started_ms, ended_ms }),
            _ => None,
        }
    }
}

/// IDs are run-local; use a new tracker after sleep, and allocate persistent IDs separately.
pub struct SessionTracker { gap_ms: u64, last_end: Option<u64>, session: u64 }
impl SessionTracker {
    pub fn new(gap_ms: u64) -> Result<Self, &'static str> {
        if gap_ms == 0 { return Err("Session gap must be greater than zero."); }
        Ok(Self { gap_ms, last_end: None, session: 0 })
    }
    pub fn assign(&mut self, segment: Segment) -> Result<u64, &'static str> {
        if segment.ended_ms < segment.started_ms || self.last_end.is_some_and(|end| segment.started_ms < end) { return Err("Segments must be ordered and non-overlapping."); }
        if self.last_end.is_none_or(|end| segment.started_ms.saturating_sub(end) >= self.gap_ms) { self.session += 1; }
        self.last_end = Some(segment.ended_ms);
        Ok(self.session)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silence_splits_without_including_silence() {
        let mut detector = Segmenter::new(1_000, 30_000).unwrap();
        assert_eq!(detector.observe(0, false).unwrap(), None);
        detector.observe(100, true).unwrap(); detector.observe(600, true).unwrap();
        assert_eq!(detector.observe(1_599, false).unwrap(), None);
        assert_eq!(detector.observe(1_600, false).unwrap(), Some(Segment { started_ms: 100, ended_ms: 600 }));
        assert_eq!(detector.finish(), None);
    }
    #[test]
    fn limit_splits_and_stop_flushes_remainder() {
        let mut detector = Segmenter::new(5_000, 2_000).unwrap();
        detector.observe(0, true).unwrap(); detector.observe(1_000, true).unwrap();
        assert_eq!(detector.observe(2_000, true).unwrap(), Some(Segment { started_ms: 0, ended_ms: 1_000 }));
        assert_eq!(detector.finish(), Some(Segment { started_ms: 2_000, ended_ms: 2_000 }));
    }
    #[test]
    fn rejects_time_reversal_without_changing_segment() {
        let mut detector = Segmenter::new(1_000, 2_000).unwrap(); detector.observe(500, true).unwrap();
        assert!(detector.observe(100, true).is_err());
        assert_eq!(detector.finish(), Some(Segment { started_ms: 500, ended_ms: 500 }));
    }
    #[test]
    fn sessions_change_after_gap_and_reject_overlap() {
        let mut tracker = SessionTracker::new(5_000).unwrap();
        assert_eq!(tracker.assign(Segment { started_ms: 0, ended_ms: 1_000 }).unwrap(), 1);
        assert_eq!(tracker.assign(Segment { started_ms: 5_999, ended_ms: 6_000 }).unwrap(), 1);
        assert_eq!(tracker.assign(Segment { started_ms: 11_000, ended_ms: 11_100 }).unwrap(), 2);
        assert!(tracker.assign(Segment { started_ms: 11_050, ended_ms: 12_000 }).is_err());
    }
}
