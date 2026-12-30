mod automatic;
mod history;
mod segmentation;
#[cfg(test)]
mod capture_guard;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{image::Image, Manager, State};
use std::sync::Mutex;
use std::process::Child;
use std::io::Write;
use std::time::Duration;

#[derive(Default)]
struct SampleProcess {
    active: bool,
    cancelled: bool,
    child: Option<Child>,
}
struct TranscriptionLock(Mutex<SampleProcess>);
struct StatusMenu(MenuItem<tauri::Wry>, MenuItem<tauri::Wry>, MenuItem<tauri::Wry>);

#[tauri::command]
async fn transcribe_sample(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    app.state::<automatic::Automatic>().while_inactive(|| {
        let state = app.state::<TranscriptionLock>();
        let mut active = state.0.lock().map_err(|e| e.to_string())?;
        if active.active { return Err("A recording is already in progress.".into()); }
        active.active = true;
        active.cancelled = false;
        Ok(())
    })?;
    let _ = app.state::<StatusMenu>().0.set_text("Sample recording / transcription in progress");
    if let Some(tray) = app.tray_by_id("capture") { let _ = tray.set_tooltip(Some("SpeakTrace — sample in progress")); }
    let result = tauri::async_runtime::spawn_blocking({ let app = app.clone(); move || run_transcriber(&app) }).await
        .map_err(|e| e.to_string()).and_then(|r| r);
    let _ = app.state::<StatusMenu>().0.set_text("Capture is off");
    if let Some(tray) = app.tray_by_id("capture") { let _ = tray.set_tooltip(Some("SpeakTrace — capture is off")); }
    app.state::<TranscriptionLock>().0.lock().map_err(|e| e.to_string()).map(|mut state| { state.active = false; state.child = None; })?;
    result
}

#[cfg(target_os = "macos")]
fn run_transcriber(app: &tauri::AppHandle) -> Result<serde_json::Value, String> {
    use std::os::unix::fs::PermissionsExt;
    let directory = std::env::temp_dir().join(format!("speaktrace-helper-{}", std::process::id()));
    std::fs::create_dir(&directory).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    let path = directory.join("transcriber");
    let result = (|| {
        std::fs::write(&path, include_bytes!(concat!(env!("OUT_DIR"), "/speaktrace-transcriber"))).map_err(|e| e.to_string())?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        {
            let state = app.state::<TranscriptionLock>();
            let mut sample = state.0.lock().map_err(|e| e.to_string())?;
            if sample.cancelled { return Err("Sample stopped.".into()); }
            sample.child = Some(std::process::Command::new(&path)
                .env("SPEAKTRACE_PARENT_PID", std::process::id().to_string())
                .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
                .spawn().map_err(|e| e.to_string())?);
        }
        let output = loop {
            let state = app.state::<TranscriptionLock>();
            let mut sample = state.0.lock().map_err(|e| e.to_string())?;
            let finished = sample.child.as_mut().expect("sample child exists")
                .try_wait().map_err(|e| e.to_string())?.is_some();
            if finished {
                let child = sample.child.take().expect("sample child exists");
                let cancelled = sample.cancelled;
                drop(sample);
                let output = child.wait_with_output().map_err(|e| e.to_string())?;
                if cancelled && output.stdout.is_empty() { return Err("Sample stopped before speech could be transcribed.".into()); }
                break output;
            }
            drop(sample);
            std::thread::sleep(Duration::from_millis(50));
        };
        let response: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|_| format!("Transcription helper failed: {}", String::from_utf8_lossy(&output.stderr)))?;
        if response.get("text").and_then(|v| v.as_str()).is_some() { Ok(response) }
        else { Err(response.get("error").and_then(|v| v.as_str()).unwrap_or("Transcription failed.").to_owned()) }
    })();
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir(directory);
    result
}

#[cfg(not(target_os = "macos"))]
fn run_transcriber(_app: &tauri::AppHandle) -> Result<serde_json::Value, String> { Err("Transcription is currently available only on macOS.".into()) }

fn stop_sample_process(state: &TranscriptionLock) -> Result<(), String> {
    let mut sample = state.0.lock().map_err(|e| e.to_string())?;
    if sample.active && !sample.cancelled {
        if let Some(child) = sample.child.as_mut() {
            if child.try_wait().map_err(|e| e.to_string())?.is_none() {
                let input = child.stdin.as_mut().ok_or("Sample control is unavailable.")?;
                input.write_all(b"stop\n").and_then(|_| input.flush())
                    .map_err(|e| format!("Could not stop sample: {e}"))?;
            }
        }
        sample.cancelled = true;
    }
    Ok(())
}

fn terminate_sample_process(state: &TranscriptionLock) {
    if let Ok(mut sample) = state.0.lock() {
        sample.cancelled = true;
        if let Some(child) = sample.child.as_mut() { let _ = child.kill(); }
    }
}

#[tauri::command]
async fn stop_sample(state: State<'_, TranscriptionLock>) -> Result<(), String> {
    stop_sample_process(&state)
}

#[tauri::command]
fn capture_status(transcription: State<'_, TranscriptionLock>) -> Result<&'static str, String> {
    let sample = transcription.0.lock().map_err(|e| e.to_string())?;
    Ok(if sample.active { "sample_in_progress" } else { "off" })
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(automatic::Automatic::default())
        .manage(TranscriptionLock(Mutex::new(SampleProcess::default())))
        .invoke_handler(tauri::generate_handler![capture_status, transcribe_sample, stop_sample, history::save_sample, history::list_history, history::delete_history_entry, history::export_history, automatic::automatic_status, automatic::start_automatic, automatic::stop_automatic])
        .setup(|app| {
            let open = MenuItem::with_id(app, "open", "Open SpeakTrace", true, None::<&str>)?;
            let status = MenuItem::with_id(app, "status", "Capture is off", false, None::<&str>)?;
            let pause = MenuItem::with_id(app, "pause", "Pause capture", false, None::<&str>)?;
            let resume = MenuItem::with_id(app, "resume", "Resume capture", false, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit SpeakTrace", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &status, &pause, &resume, &quit])?;
            app.manage(StatusMenu(status, pause, resume));

            // A small monochrome waveform works as a native template image in the macOS menu bar.
            let icon = waveform_icon();

            TrayIconBuilder::with_id("capture")
                .icon_templated(icon)
                .menu(&menu)
                .tooltip("SpeakTrace — capture is off")
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "pause" => automatic::pause_from_tray(app),
                    "resume" => automatic::resume_from_tray(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building SpeakTrace")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                automatic::shutdown(app);
                terminate_sample_process(&app.state::<TranscriptionLock>());
            }
        });
}

fn waveform_icon() -> Image<'static> {
    let size = 18usize;
    let mut rgba = vec![0u8; size * size * 4];
    let bars = [(3usize, 7usize), (6, 12), (9, 15), (12, 10), (15, 6)];

    for (x, height) in bars {
        let top = (size - height) / 2;
        for y in top..top + height {
            let offset = (y * size + x) * 4;
            rgba[offset..offset + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
    }

    Image::new_owned(rgba, size as u32, size as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_before_spawn_marks_sample_cancelled() {
        let state = TranscriptionLock(Mutex::new(SampleProcess {
            active: true,
            ..Default::default()
        }));
        stop_sample_process(&state).unwrap();
        assert!(state.0.lock().unwrap().cancelled);
    }

    #[test]
    fn stop_sends_request_to_running_helper() {
        let child = std::process::Command::new("/bin/cat").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let state = TranscriptionLock(Mutex::new(SampleProcess {
            active: true,
            child: Some(child),
            ..Default::default()
        }));
        stop_sample_process(&state).unwrap();
        let mut sample = state.0.lock().unwrap();
        assert!(sample.cancelled);
        let child = sample.child.take().unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"stop\n");
    }
}
