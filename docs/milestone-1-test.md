# Milestone 1: manual journal test

This is one end-to-end pass for the manual journal. Use a private setting without other people's speech, and use disposable sample phrases. Export files are separate, unencrypted copies: choose a local folder you control and delete the test export afterward.

1. Restart the development app with `npm run tauri dev`. Confirm the window and menu-bar menu say capture is off. History entries saved previously should still be present.
2. Select **Record sample**, say a short sentence, and let the 10-second sample finish. Confirm a transcript appears, helper-only metrics are labeled, and the window and menu bar return to capture off. Enter the words you said in the optional comparison field and check that a word-error rate appears.
3. Start another sample, speak for a few seconds, then select **Stop sample**. Confirm the microphone indicator goes away and the app eventually shows the words recognized so far, or clearly says no speech was recognized. Stop does not save automatically.
4. Save the sample and confirm it appears with a plausible local timestamp. Quit SpeakTrace from the menu bar, restart it, and confirm the saved entry remains. The optional reference text should not have been saved.
5. Search for a word in your test transcript, then search for a word that is absent. Check the matching and no-results states. Clear search; try **Today**, **Last 7 days** and **All time**. The first two use your local calendar date.
6. Select **Export all as JSON**, cancel the save dialog, and confirm no export is created. Open it again and save to a local test file. Open that file and check that it contains the saved entries and timestamps. Export includes all entries even if a search or date filter is active. Delete the test export when finished.
7. Delete only your disposable test entry, confirm the prompt, and verify it disappears. Restart and confirm it stays deleted. If the sample is still on screen after deleting its corresponding history entry, it should say it is not saved and allow you to save it again.
8. Check the menu-bar status and quit while a sample is active. Confirm the microphone indicator goes away. If a permission prompt happens to appear, stopping the sample should cancel the operation; do not change existing permission settings just for this test.

Record any unexpected behavior, including the screen, action, displayed message and whether the microphone indicator stayed on. Accuracy is not established by one sample; compare several samples in quiet and typical conditions later. These steps do not verify speaker identification or safe meeting detection: neither is implemented.
