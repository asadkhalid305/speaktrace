# Path to daily use

## Current boundary

SpeakTrace has a window, a tray and an explicitly requested 10-second sample using Apple's on-device English recognizer. A successful sample demonstrates feasibility on one Mac; it does not establish accuracy, continuous operation or total system cost. Samples and reference text disappear on reload unless the sample transcript is explicitly saved to local history; reference text and raw audio are not saved. History supports listing, text search, individual deletion and JSON export. Automatic capture starts on launch and uses the default microphone. It needs live testing. The user can pause it for meetings. Speaker identification and language feedback are later milestones. Early Stop has worked in a hands-on sample; permission and helper lifecycle safeguards still require verification. The tray reports a sample in progress while the helper is running; this includes setup and transcription, so it is not an exact microphone indicator.

The microphone may capture anyone nearby. Foreground app information is only context: a meeting can run in a browser, in the background or on another device. App exclusions alone cannot guarantee meeting or speaker privacy. Until a deliberate consent and exclusion workflow is implemented and validated, avoid recording meetings and other people without appropriate consent.

## Milestones

The grouped milestones and their acceptance criteria live in [PLAN.md](PLAN.md). The current milestone combines sample controls and local history into one manual journal; its complete review steps are in [milestone-1-test.md](milestone-1-test.md). Later milestones cover privacy-aware automatic capture, local insights, and daily-use reliability. Exact meeting safeguards require a product decision before enabling background capture.

## Decisions and evidence

Apple's recognizer is a useful starting point because it already works locally on this Mac; it depends on macOS availability, permissions and installed language support. A different local model may improve accuracy or portability, but adds model downloads, storage and resource costs. Compare representative measurements before switching. Swift currently accesses Apple's speech APIs, Rust launches the helper and owns the tray, and React presents the result. A longer-lived capture process needs explicit lifecycle and cancellation ownership across those boundaries.

Compare several samples with manually checked reference text, including spontaneous speech, different microphones, accents, background noise and varied distances. Word error rate is informative but misses punctuation and whether mistakes change meaning; inspect examples as well. Measurements displayed by the app cover only the helper, not the Tauri app or system speech services. Measure total CPU, memory, energy and battery impact across the app and macOS services, including idle and long-running use, sleep/wake and device changes. Record the macOS version, hardware, language resources and conditions with results. Do not retain other people's speech for evaluation without appropriate consent.
