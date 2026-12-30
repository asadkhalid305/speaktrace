# SpeakTrace plan

## Goal and working rhythm

SpeakTrace is a local-first macOS speaking journal. The long-term goal is to detect and transcribe everyday speech automatically, organize it into useful history, and use local language models to surface recurring grammar and clarity issues. Raw audio stays off disk by default, and no hosted account or cloud AI is required.

Work in complete, reviewable milestones: implement related features together, run automated and practical checks, then provide one consolidated manual test guide. Do not start the next milestone until the user has had the opportunity to test the current one and report problems. Keep changes in small, meaningful commits while preserving existing local work.

Automatic capture starts on app launch, subject to macOS microphone and speech permissions. The window and menu bar show capture status and provide controls to pause and resume. Foreground-app exclusions cannot reliably detect meetings or distinguish speakers; the microphone can hear other people even outside meetings. Do not capture private conversations without appropriate consent and workplace authorization.

## Milestone 1 — A usable manual journal

- Record an explicitly requested local sample, stop early, show the result and explain permissions or errors.
- Keep capture status visible in the window and menu bar; shut down the helper when the app exits.
- Compare recognition against optional reference text and show helper-only measurements with their limitations.
- Explicitly save original recognized text and timestamp to local SQLite; list, search, filter by date, delete and export history.
- Keep raw audio and comparison text off disk, make export copies clear, and explain storage and deletion limitations.
- Verify recording, stop, restart, search, filters, delete and export together using [the milestone 1 test guide](milestone-1-test.md).

**Status:** The user tested the manual journal and reported the checks worked. A delayed Stop acknowledgement was corrected and the user confirmed it looked good. This milestone does not include app context or automatic capture.

## Milestone 2 — Privacy-aware automatic capture

- Design continuous microphone ownership and on-device recognition using evidence from the sample, including realistic accuracy, energy, CPU and memory measurements across the app and macOS services.
- Start capture when the app opens, show status in the window and tray, and provide pause and resume.
- Continuously transcribe in bounded requests, persist timestamped segments, and group nearby segments into sessions using an idle gap.
- Capture foreground app name and bundle ID as approximate context only. Meeting detection and app exclusions are deferred; pause manually when needed.
- Handle sleep/wake, device and permission changes, helper failures and incomplete transcription. Test microphone release and honest status during every transition.
- Review the entire capture/privacy workflow and obtain the user's feedback before starting regular use.

**Status:** Automatic capture starts when the app opens. Pause and Resume are available in the window and menu bar. Capture stops on quit, sleep, input failure or device change. Microphone and speech permissions are requested by macOS when needed. Meeting prompts and detection are deferred. The user manually pauses during meetings and other conversations they do not want captured. The user reports the app is working and intends to observe it over time. Accuracy, resource use, device changes, sleep and longer-term reliability still need real-world validation. Pausing or quitting can discard unfinished transcription. The milestone is implemented for trial use, not yet validated for dependable daily use.

## Milestone 3 — Local language insights

- Analyze selected saved transcripts on demand with a suitable local model; preserve original recognized text.
- Present a few useful issues with the original sentence, a suggested correction and a short explanation; distinguish possible transcription errors from language errors.
- Allow dismissal and recognition-error marking; assess recurring patterns in comparable contexts and normalize by word count.
- Evaluate insight quality and resource costs before automatic or scheduled reports.

## Milestone 4 — Daily-use reliability and distribution

- Test representative use over a week; refine segmentation, session boundaries, accuracy, battery use and recovery.
- Complete retention, deletion, backup, model storage and installation documentation; add optional launch on login only with clear capture controls.
- Evaluate speaker verification and pronunciation separately; text alone cannot measure articulation or reliably identify a speaker.
- Prepare signing and notarization if sharing the Mac app becomes a goal.

## Technical orientation

React and TypeScript render the interface. Tauri connects it to a Rust backend, and a small Swift helper uses Apple speech APIs. SQLite stores saved text on the Mac. Apple on-device speech recognition is the current starting point, not yet a proven choice for continuous use; compare it with other local approaches only after realistic measurements. See [the desktop guide](desktop-guide.md) and [the path to daily use](daily-use-path.md).
