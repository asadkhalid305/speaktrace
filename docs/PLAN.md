# SpeakTrace plan

## Goal

Help me improve the grammar and clarity of my everyday spoken English. Capture my speech on my Mac, keep a timestamped history with app context, and later give me a few useful corrections and track recurring patterns over time.

This is a personal tool first. It should work locally without a hosted account or cloud AI.

## Milestone 1 — Desktop foundation

- Create a fresh Tauri 2 app with React and TypeScript.
- Add a menu bar icon with visible capture status, pause, resume and quit.
- Add a simple history window and settings.
- Explain the web interface, Rust backend and Tauri commands in the desktop guide.
- Establish the macOS build prerequisites and document the commands.

## Milestone 2 — Local speech capture

- Study Handy's audio input, voice activity detection, model download and transcription interfaces.
- Prototype microphone capture and local transcription using one speech model.
- Start only after the user grants microphone permission and enables capture.
- Split speech on silence and save timestamped segments. Group nearby segments into sessions, starting a new session after a configurable idle gap or sleep.
- Store the original recognized text without grammar rewriting. Recognition can still normalize speech or make mistakes.
- Keep raw audio off disk by default. Consider short, explicitly enabled clips for checking recognition later.

## Milestone 3 — Context and daily use

- Record the foreground app's name and bundle ID near each segment. Use a small macOS bridge if needed.
- Treat the foreground app as context, not proof of who was speaking or whom the user addressed.
- Add local SQLite history, search, date filters, delete and export.
- Handle sleep, device changes, permission changes and transcription failures.
- Add pause until resumed, timed pause, app exclusions and optional launch on login.
- Review privacy before enabling capture by default. Do not capture other people's private speech without authorization. Exclude meetings by default unless appropriate consent and workplace rules allow capture. A microphone can still pick up other people outside meeting apps.

## Milestone 4 — Feedback

- Analyze selected transcripts with a local language model, initially on demand.
- Show up to three useful recurring issues with the original sentence, a simple correction and a short explanation.
- Let the user dismiss incorrect feedback and flag transcription errors.
- Compare recurring issues across similar contexts and normalize counts by word count.
- Add scheduled daily reports only after the feedback is useful.

## Milestone 5 — Reliability and distribution

- Observe real usage over a week and adjust session boundaries and resource use.
- Investigate speaker verification and audio based pronunciation feedback separately. Text alone cannot measure articulation.
- Document installation, data deletion and model storage.
- Prepare a signed and notarized Mac build if sharing becomes a goal. Apple Developer ID signing requires appropriate membership.

## First checkpoint

Deliver the menu bar shell and history window with a clear capture status. Then demonstrate one local transcription before committing to continuous capture. Review the design and resource use at each milestone.
