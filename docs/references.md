# Reference notes

## Handy

[Handy](https://github.com/cjpais/handy) uses React and TypeScript for the interface, Tauri for the desktop shell, and Rust for audio and transcription. It is MIT licensed.

Useful areas to study in the local reference checkout

- `src-tauri/src/managers/audio.rs` manages audio recording.
- `src-tauri/src/managers/transcription.rs` loads and runs local speech engines.
- `src-tauri/src/managers/model.rs` manages model files and downloads.
- `src-tauri/src/transcription_coordinator.rs` coordinates shortcut driven recording and processing.

SpeakTrace starts with its own code and identity. The capture lifecycle needs speech detection and session boundaries instead of Handy's shortcut driven lifecycle. Review licensing and preserve required notices if any code is copied.

## Screenpipe

[Screenpipe](https://github.com/screenpipe/screenpipe) is a broad computer activity capture product. It is outside our product scope. Its capture implementation may be useful for targeted research if Handy does not answer a technical question. Check the license of the specific version before reusing code.

## Reference checkout

The existing Handy checkout was behind its remote when reviewed. It was inspected without modification. These notes describe that checkout and should be checked against upstream before copying any implementation.
