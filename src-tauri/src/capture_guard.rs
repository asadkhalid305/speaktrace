//! Capture permission and lifecycle policy. It never opens a microphone itself.
//! Activity labels are hints; none proves speaker identity or consent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State { Off, Armed, AwaitingConfirmation, Starting, Capturing, Stopping, Paused, Error }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity { None, AllowedActivity, PossibleMeeting, Unknown }

pub struct Guard {
    state: State,
    after_stop: Option<State>,
    activity: Activity,
    generation: u64,
}
impl Default for Guard {
    fn default() -> Self { Self { state: State::Off, after_stop: None, activity: Activity::Unknown, generation: 0 } }
}
impl Guard {
    pub fn state(&self) -> State { self.state }
    pub fn enable(&mut self) {
        if matches!(self.state, State::Off | State::Paused) { self.state = State::Armed; }
    }
    fn transition(&mut self, next: State) {
        if matches!(self.state, State::Starting | State::Capturing | State::Stopping) {
            self.after_stop = Some(next);
            self.state = State::Stopping;
        } else { self.state = next; }
    }
    pub fn observe(&mut self, activity: Activity, generation: u64) {
        let changed = self.activity != activity || self.generation != generation;
        self.activity = activity; self.generation = generation;
        if matches!(self.state, State::Off | State::Paused | State::Error) { return; }
        if self.state == State::Stopping {
            // Do not automatically restart while a previous input is being released.
            if activity == Activity::Unknown { self.after_stop = Some(State::Error); }
            else if changed && self.after_stop != Some(State::Paused) && self.after_stop != Some(State::Off) { self.after_stop = Some(State::Armed); }
            return;
        }
        let next = match activity {
            Activity::Unknown => Some(State::Error),
            Activity::None => Some(State::Armed),
            Activity::AllowedActivity if changed || self.state == State::Armed => Some(State::Starting),
            Activity::PossibleMeeting if changed || self.state == State::Armed => Some(State::AwaitingConfirmation),
            _ => None,
        };
        if let Some(next) = next { self.transition(next); }
    }
    pub fn confirm_meeting(&mut self, generation: u64) -> bool {
        if self.state != State::AwaitingConfirmation || self.activity != Activity::PossibleMeeting || generation != self.generation { return false; }
        self.state = State::Starting; true
    }
    pub fn input_started(&mut self, generation: u64) -> bool {
        if self.state != State::Starting || self.generation != generation { return false; }
        self.state = State::Capturing; true
    }
    /// Call only after the input process has exited and the microphone is released.
    pub fn input_stopped(&mut self) -> bool {
        if self.state != State::Stopping { return false; }
        self.state = self.after_stop.take().unwrap_or(State::Error); true
    }
    pub fn pause(&mut self) { self.transition(State::Paused); }
    pub fn disable(&mut self) { self.transition(State::Off); }
    pub fn fail(&mut self) { self.transition(State::Error); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_requires_enable_and_verified_stop() {
        let mut guard = Guard::default(); guard.observe(Activity::AllowedActivity, 1);
        assert_eq!(guard.state(), State::Off);
        guard.enable(); guard.observe(Activity::AllowedActivity, 1);
        assert_eq!(guard.state(), State::Starting); assert!(guard.input_started(1));
        guard.pause(); assert_eq!(guard.state(), State::Stopping);
        assert!(guard.input_stopped()); assert_eq!(guard.state(), State::Paused);
        guard.observe(Activity::AllowedActivity, 2); assert_eq!(guard.state(), State::Paused);
    }
    #[test]
    fn meeting_consent_cannot_transfer_to_another_episode() {
        let mut guard = Guard::default(); guard.enable(); guard.observe(Activity::PossibleMeeting, 1);
        assert!(!guard.confirm_meeting(2)); assert!(guard.confirm_meeting(1)); assert!(guard.input_started(1));
        guard.observe(Activity::PossibleMeeting, 2);
        assert_eq!(guard.state(), State::Stopping);
        guard.observe(Activity::PossibleMeeting, 2);
        assert!(guard.input_stopped());
        assert_eq!(guard.state(), State::AwaitingConfirmation); assert!(!guard.confirm_meeting(1));
    }
    #[test]
    fn monitoring_loss_requires_stop_and_remains_error() {
        let mut guard = Guard::default(); guard.enable(); guard.observe(Activity::AllowedActivity, 1); guard.input_started(1);
        guard.observe(Activity::Unknown, 2); assert_eq!(guard.state(), State::Stopping);
        assert!(!guard.input_started(2)); guard.input_stopped(); assert_eq!(guard.state(), State::Error);
        guard.disable(); guard.enable(); guard.observe(Activity::None, 3); assert_eq!(guard.state(), State::Armed);
        guard.fail(); assert_eq!(guard.state(), State::Error);
    }
    #[test]
    fn stale_start_is_rejected_after_pause() {
        let mut guard = Guard::default(); guard.enable(); guard.observe(Activity::AllowedActivity, 1);
        guard.pause(); assert!(!guard.input_started(1));
        assert_eq!(guard.state(), State::Stopping); assert!(guard.input_stopped()); assert_eq!(guard.state(), State::Paused);
    }
}
