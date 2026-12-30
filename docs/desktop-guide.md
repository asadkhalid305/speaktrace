# Desktop development guide

## The stack

React and TypeScript render the interface in a desktop web view. Tauri creates the application window and connects the interface to Rust. Rust can access operating system resources and run audio processing without blocking the interface.

The interface calls Rust through Tauri commands. Rust can emit events when capture status changes or a transcript is ready.

The first shell lives in `src/` and `src-tauri/`. React renders History and Settings. The Rust side owns a macOS tray menu with an explicit “Capture is off” status and Open and Quit actions. Pause and Resume are available in the menu bar and History. The small tray waveform is drawn in Rust as a monochrome template image.

The manual sample status is queried with `capture_status`. The automatic helper sends separate status updates for the window and menu bar.

## macOS integration

The menu bar icon and its menu let SpeakTrace run without an open window. Microphone access requires macOS permission and an explanation of why the app needs it. A native macOS API can identify the foreground application. This does not reliably identify the conversation partner.

The app should stop capture immediately when paused. Sleep and wake, microphone changes and permission revocation need explicit handling.

## Build tools

Development requires Node.js and a package manager, Rust with Cargo, and Apple's development tools. For macOS desktop development, the Xcode Command Line Tools include the compiler and SDK; the full Xcode app is not required. See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for current requirements.

On the initial development Mac, Node.js and the Apple Command Line Tools were already installed. Rust was installed using Homebrew's `rustup` package, with the stable toolchain selected. Rustup manages Rust versions, `rustc` compiles Rust code, and Cargo manages Rust dependencies and builds.

To check the setup in a new terminal:

```sh
node --version
npm --version
rustup show active-toolchain
cargo --version
xcode-select -p
xcrun --show-sdk-path
```

If Rust commands are unavailable in an existing terminal, open a new one. On this Mac, the Homebrew rustup directory was added to `~/.zprofile` so new login shells can find it. A native Rust program has been compiled and run successfully; the Tauri development app has been run successfully.

A local development build can run on the developer's Mac. Sharing a polished build generally involves signing and notarization with Apple.

## First shell commands

From the repository root, install the JavaScript packages and start the Tauri development app:

```sh
npm install
npm run tauri dev
```

Create a production frontend bundle with `npm run build`. The Tauri config points its frontend output at `dist/` and runs the Vite server on port 1420 during development. History shows saved samples and completed automatic transcripts.

## Learning milestones

As each milestone lands, document what changed, where the main files live, and how to observe the behavior. Keep the focus on the parts a TypeScript developer needs to understand when debugging.

## Short local transcription prototype

The History screen can request one 10-second recording. The native helper in `src-tauri/native/Transcribe.swift` requests macOS microphone and speech recognition permissions, requires Apple's on-device English recognizer, and sends the text back to the window. It does not write captured audio to disk. The result disappears on reload unless you explicitly save it to history.

The helper is compiled by `src-tauri/build.rs` using the Swift compiler from Apple's development tools. On-device recognition availability depends on macOS and the installed language resources. The permission prompts and recognition need to be checked on the actual Mac. During the prototype, the menu bar reports that a sample is in progress; the recognition result may contain errors.

The sample button starts a helper process; its status includes permission waiting and transcription, not only active microphone use. Stop sample immediately shows a stopping state and asks the helper to stop the microphone and finish recognizing audio already received. This visual acknowledgement does not itself confirm the microphone has stopped. The result appears when ready; stopping before recognizable speech produces a message instead. Transcription may take a few seconds, and the status stays active until the helper exits. The window polls the backend, including after a reload; unavailable status is shown explicitly. Permission requests time out after 60 seconds each. On app exit Rust terminates the helper; the helper also monitors its parent and exits if the app disappears. These paths still need hands-on verification with the microphone, permission prompts and force quit on the development Mac. Avoid recording meetings, and remember that a microphone may pick up other people even outside meetings. See [the path to daily use](daily-use-path.md).

## Evaluating the sample

After recording, enter the words actually spoken to compare them with the transcription. Word error rate counts substitutions, insertions and deletions relative to the reference, ignoring case and punctuation. It can exceed 100% when many words are inserted. Try several short samples in quiet and typical conditions; one sample cannot establish accuracy.

Elapsed time covers microphone setup through transcription completion. CPU time and peak resident memory cover the short-lived helper process only, including setup and permission waiting. They do not include the Tauri app, macOS speech services, system-wide energy use or model downloads, so they cannot estimate the cost of continuous capture. Use Activity Monitor or Instruments to measure the full system during realistic use before deciding on continuous capture. Reference text and measurements are kept only in the current window; the recognized text is saved only when requested.

## Local sample history

After a sample, select **Save to history** to store the recognized text and recording start time. History loads on startup, can be searched by text and filtered by local date, and individual entries can be deleted after confirmation. **Export all as JSON** opens a save dialog and exports every saved entry, even when search is active. The exported file is a separate, unencrypted copy; the chosen folder may sync or be backed up. Cancelling the dialog writes nothing. The Rust commands and SQLite schema are in `src-tauri/src/history.rs`; the database is `history.sqlite3` in Tauri's app-data directory (normally `~/Library/Application Support/dev.speaktrace.app/` on macOS). Its containing directory is restricted to the current user. SQLite secure deletion is enabled, but backups, filesystem snapshots and other copies may retain deleted text. Automatic segments also include approximate foreground app context when available. Verify saving, restarting, deletion, export and storage errors on the development Mac before relying on the history.

The complete manual review for this milestone is in [milestone-1-test.md](milestone-1-test.md). Run the history filter tests with `node --test tests/history-filters.test.mjs` and Rust tests with `cd src-tauri && cargo test --lib`.

## Automatic capture

SpeakTrace starts automatic capture when the window opens and uses the selected default microphone. macOS requests microphone and speech recognition permissions when needed. Pause and Resume are available in the menu bar and the window. Quitting the app stops its helper. After sleep or an audio-device change, capture stops and requires Resume. The app does not detect meetings or show a consent prompt, so pause manually for conversations you do not want captured.

The helper continuously feeds microphone buffers to Apple’s on-device English recognizer and starts a new recognition request after at most 50 seconds. Earlier requests finish asynchronously while input continues. Empty results are discarded. Rust assigns completed transcripts to sessions and writes them to SQLite. Pause discards unfinished speech. Raw audio remains in memory. The bounded buffer can overflow under load, in which case capture stops with an error. Recognition can still miss or change words, especially at request boundaries.

Run the [automatic capture test guide](milestone-2-test.md) before relying on capture. Check the microphone indicator, input devices, transcription and restart behavior on the development Mac.
