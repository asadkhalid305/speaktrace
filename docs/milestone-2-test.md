# Automatic capture test

Use a private setting and disposable phrases. SpeakTrace starts listening on launch once macOS microphone and speech recognition permissions have been granted. Pause it for meetings or other conversations you do not want transcribed.

1. Start `npm run tauri dev`. Confirm the window and menu bar show the microphone is listening. Speak without using another app and check that completed phrases appear in History.
2. Speak while using another app, including ChatGPT. Confirm there is no meeting prompt and completed phrases appear in History.
3. Pause from the menu bar. Confirm SpeakTrace releases its microphone and adds no entries while paused. Resume from the menu bar and verify transcription resumes. Repeat using the window controls.
4. Quit SpeakTrace while it is listening. Confirm its microphone use stops. Reopen it and confirm capture starts again.
5. Test a headset, AirPods and built-in microphone. Change the selected input while listening. Capture should stop and show a message; select Resume to use the new device. Test sleep and wake similarly.
6. Check History search, session grouping and export. Compare several phrases to the recognized text. Use Activity Monitor to compare CPU and memory while idle, paused and listening.

A pause of around 8 seconds can create a separate entry. The recognizer can finalize earlier, and a long request is capped at 50 seconds. The current detector may miss quiet speech or react to background noise. Pause discards speech that has not finished transcribing.
