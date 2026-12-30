//! Experimental permission policy, not actual microphone status.
//! AllowedActivity means an explicitly configured trigger, not proof the user is alone.
//! A controller must stop and confirm input release before presenting an inactive status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State { Off, Armed, AwaitingConfirmation, Starting, Capturing, Paused, Error }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity { None, AllowedActivity, PossibleMeeting, Unknown }

pub struct Guard {
    state: State,
    activity: Activity,
    generation: u64,
}

impl Default for Guard {
    fn default() -> Self { Self { state: State::Off, activity: Activity::Unknown, generation: 0 } }
}

impl Guard {
    pub fn state(&self) -> State { self.state }
    pub fn enable(&mut self) {
        if self.state == State::Off || self.state == State::Paused { self.state = State::Armed; }
    }
    /// A generation identifies a specific activity episode; approval must not carry over.
    pub fn observe(&mut self, activity: Activity, generation: u64) {
        let changed = self.activity != activity || self.generation != generation;
        self.activity = activity;
        self.generation = generation;
        if matches!(self.state, State::Off | State::Paused | State::Error) { return; }
        if activity == Activity::Unknown { self.state = State::Error; return; }
        if activity == Activity::None { self.state = State::Armed; return; }
        if changed || self.state == State::Armed {
            self.state = match activity {
                Activity::AllowedActivity => State::Starting,
                Activity::PossibleMeeting => State::AwaitingConfirmation,
                _ => State::Error,
            };
        }
    }
    /// Caller is responsible for presenting consent language and asking before confirming.
    pub fn confirm_meeting(&mut self, generation: u64) -> bool {
        if self.state != State::AwaitingConfirmation || self.activity != Activity::PossibleMeeting || generation != self.generation { return false; }
        self.state = State::Starting;
        true
    }
    /// State becomes Capturing only after the actual input has started successfully.
    pub fn input_started(&mut self, generation: u64) -> bool {
        if self.state != State::Starting || self.generation != generation { return false; }
        self.state = State::Capturing;
        true
    }
    pub fn pause(&mut self) { self.state = State::Paused; }
    pub fn disable(&mut self) { self.state = State::Off; }
    pub fn fail(&mut self) { self.state = State::Error; }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_requires_enable_and_actual_start() {
        let mut guard = Guard::default();
        guard.observe(Activity::AllowedActivity, 1);
        assert_eq!(guard.state(), State::Off);
        guard.enable(); guard.observe(Activity::AllowedActivity, 1);
        assert_eq!(guard.state(), State::Starting);
        assert!(guard.input_started(1));
        assert_eq!(guard.state(), State::Capturing);
        guard.pause(); guard.observe(Activity::AllowedActivity, 2);
        assert_eq!(guard.state(), State::Paused);
    }
    #[test]
    fn meeting_consent_does_not_transfer_to_new_episode() {
        let mut guard = Guard::default(); guard.enable();
        guard.observe(Activity::PossibleMeeting, 1);
        assert_eq!(guard.state(), State::AwaitingConfirmation);
        assert!(!guard.confirm_meeting(2));
        assert!(guard.confirm_meeting(1)); assert!(guard.input_started(1));
        guard.observe(Activity::PossibleMeeting, 2);
        assert_eq!(guard.state(), State::AwaitingConfirmation);
    }
    #[test]
    fn monitoring_loss_and_pause_fail_closed() {
        let mut guard = Guard::default(); guard.enable();
        guard.observe(Activity::AllowedActivity, 1); guard.input_started(1);
        guard.observe(Activity::Unknown, 2);
        assert_eq!(guard.state(), State::Error);
        assert!(!guard.input_started(2));
        guard.disable(); guard.enable(); guard.observe(Activity::None, 3);
        assert_eq!(guard.state(), State::Armed);
        guard.fail(); assert_eq!(guard.state(), State::Error);
    }
}
