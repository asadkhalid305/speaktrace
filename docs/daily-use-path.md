# Path to daily use

## Current boundary

SpeakTrace has a window, a tray and an explicitly requested 10-second sample using Apple's on-device English recognizer. A successful sample demonstrates feasibility on one Mac; it does not establish accuracy, continuous operation or total system cost. The sample and reference text live in window memory and disappear on reload. There is no saved history, continuous capture, speaker identification, meeting detection or language feedback. The sample cannot currently be stopped early, and permission prompts can wait indefinitely. The tray reports a sample in progress while the helper is running; this includes setup and transcription, so it is not an exact microphone indicator.

The microphone may capture anyone nearby. Foreground app information is only context: a meeting can run in a browser, in the background or on another device. App exclusions alone cannot guarantee meeting or speaker privacy. Until a deliberate consent and exclusion workflow is implemented and validated, avoid recording meetings and other people without appropriate consent.

## Reviewable checkpoints

1. **Make samples safer and evaluate them.** Add a real stop action that terminates the helper and releases the microphone, handle permission and helper failures, and verify status across the window, tray, cancellation and app exit. Test repeat samples across quiet and ordinary conditions. This establishes control and evidence before a longer-lived microphone process exists.
2. **Build a local history for explicitly selected samples.** Save timestamped original recognized text in SQLite, show it after restart, and provide deletion and export. Keep raw audio off disk. Check storage location, migration and failure behavior. This delivers a useful journal without requiring background capture.
3. **Design and test opt-in capture.** Agree on meeting and bystander safeguards, then build explicit enable, pause and stop with state driven by the actual capture process. Start off on launch; stop on errors, sleep and permission or device changes until safe behavior is verified. Test that pausing releases the microphone and that both window and tray report actual state. No exclusion or foreground-app signal should be presented as reliable speaker identification.
4. **Add segments, sessions and context.** Split on silence; group nearby segments using an adjustable idle gap and a new session after sleep. Store timestamps and foreground app name and bundle ID as approximate context. Test long speech, silence, restarts and transcription failures before regular use.
5. **Add feedback on demand.** Assess selected transcripts locally, retain original text, expose uncertainty and allow dismissal or marking recognition errors. Validate usefulness before scheduled reports or pattern tracking.
6. **Harden daily use and distribution.** Measure a week of representative use, handle lifecycle and storage failures, and document deletion, installation and model storage. Signing and notarization matter if distributing outside development.

The order establishes privacy control first, then a recoverable journal, then more automation. The history checkpoint can use sample transcripts while continuous capture is still under review. Exact scope and behavior of meeting safeguards require a product decision before enabling background capture.

## Decisions and evidence

Apple's recognizer is a useful starting point because it already works locally on this Mac; it depends on macOS availability, permissions and installed language support. A different local model may improve accuracy or portability, but adds model downloads, storage and resource costs. Compare representative measurements before switching. Swift currently accesses Apple's speech APIs, Rust launches the helper and owns the tray, and React presents the result. A longer-lived capture process needs explicit lifecycle and cancellation ownership across those boundaries.

Compare several samples with manually checked reference text, including spontaneous speech, different microphones, accents, background noise and varied distances. Word error rate is informative but misses punctuation and whether mistakes change meaning; inspect examples as well. Measurements displayed by the app cover only the helper, not the Tauri app or system speech services. Measure total CPU, memory, energy and battery impact across the app and macOS services, including idle and long-running use, sleep/wake and device changes. Record the macOS version, hardware, language resources and conditions with results. Do not retain other people's speech for evaluation without appropriate consent.
