# SpeakTrace

A personal macOS speaking journal. The goal is to capture your spoken English locally, review what you said in context, and eventually practice recurring improvements.

## Status

A desktop shell and a short local transcription prototype are available. Sample transcripts can be saved to local history; automatic capture starts on launch on macOS 14.2 or later. See the [milestone 2 test guide](docs/milestone-2-test.md).

## Start here

- [Project plan](docs/PLAN.md) describes the scope and milestones.
- [Desktop development guide](docs/desktop-guide.md) explains the stack and how its parts communicate.
- [Reference notes](docs/references.md) describe what we learned from Handy and Screenpipe.

The stack is React, TypeScript, Tauri and a small Rust backend. The first target is macOS. Audio stays on the device.

## Development

Prerequisites and setup checks are documented in [docs/desktop-guide.md](docs/desktop-guide.md). Once dependencies are installed:

```sh
npm install
npm run tauri dev
```
