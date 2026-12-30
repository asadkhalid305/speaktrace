use crate::{
    history,
    segmentation::{Segment, SessionTracker},
    StatusMenu, TranscriptionLock,
};
use serde::Serialize;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::Mutex,
};
use tauri::{Emitter, Manager};

#[derive(Clone, Serialize)]
pub struct Status {
    pub state: String,
    detail: String,
    consent_token: Option<String>,
}

impl Status {
    fn new(state: &str, detail: &str) -> Self {
        Self {
            state: state.into(),
            detail: detail.into(),
            consent_token: None,
        }
    }
}

struct Runtime {
    child: Option<Child>,
    helper_path: Option<std::path::PathBuf>,
    run: u64,
    status: Status,
}
impl Default for Runtime {
    fn default() -> Self {
        Self {
            child: None,
            helper_path: None,
            run: 0,
            status: Status::new("off", ""),
        }
    }
}
#[derive(Default)]
pub struct Automatic(Mutex<Runtime>);
impl Automatic {
    // The sample command holds this lock while reserving its own microphone slot.
    pub(crate) fn while_inactive<T>(
        &self,
        action: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let runtime = self.0.lock().map_err(|e| e.to_string())?;
        if runtime.child.is_some() {
            return Err("Turn off or pause automatic capture before recording a sample.".into());
        }
        action()
    }
}

#[tauri::command]
pub async fn automatic_status(state: tauri::State<'_, Automatic>) -> Result<Status, String> {
    Ok(state.0.lock().map_err(|e| e.to_string())?.status.clone())
}

fn publish(app: &tauri::AppHandle, runtime: &Runtime) {
    let label = match runtime.status.state.as_str() {
        "starting" => "Automatic capture: starting",
        "armed" => "Automatic capture: waiting for activity",
        "consent" => "Possible meeting: confirmation required",
        "capturing" => "Automatic capture: microphone listening",
        "finishing" => "Automatic capture: finishing transcript",
        "stopping" => "Automatic capture: stopping",
        "paused" => "Automatic capture: paused",
        "error" => "Automatic capture: needs attention",
        _ => "Capture is off",
    };
    let pause_enabled = runtime.child.is_some();
    let ui = app.clone();
    let _ = app.run_on_main_thread(move || {
        let menu = ui.state::<StatusMenu>();
        let _ = menu.0.set_text(label);
        let _ = menu.1.set_enabled(pause_enabled);
        if let Some(tray) = ui.tray_by_id("capture") {
            let _ = tray.set_tooltip(Some(label));
        }
    });
    let _ = app.emit("automatic-status", &runtime.status);
}

#[tauri::command]
pub async fn start_automatic(
    app: tauri::AppHandle,
    acknowledged: bool,
    trusted_apps: String,
    gap_minutes: u64,
) -> Result<(), String> {
    if !acknowledged {
        return Err("Confirm the microphone privacy notice first.".into());
    }
    if !(1..=60).contains(&gap_minutes) {
        return Err("Choose a session gap from 1 to 60 minutes.".into());
    }
    let trusted: Vec<_> = trusted_apps
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .collect();
    if trusted.len() > 20
        || trusted.iter().any(|id| {
            id.len() > 255
                || !id.contains('.')
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
        })
    {
        return Err("Enter up to 20 comma-separated app bundle IDs.".into());
    }
    let trusted = trusted.join(",");
    tauri::async_runtime::spawn_blocking(move || launch(&app, &trusted, gap_minutes * 60_000))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(target_os = "macos")]
fn launch(app: &tauri::AppHandle, trusted: &str, gap: u64) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let state = app.state::<Automatic>();
    let mut runtime = state.0.lock().map_err(|e| e.to_string())?;
    if runtime.child.is_some() {
        return Err("Automatic capture is already enabled.".into());
    }
    if app
        .state::<TranscriptionLock>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .active
    {
        return Err("Wait for the manual sample to finish.".into());
    }
    let db = history::open(app)?;
    runtime.run += 1;
    let run = runtime.run;
    let directory =
        std::env::temp_dir().join(format!("speaktrace-auto-{}-{run}", std::process::id()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&directory)
        .map_err(|e| e.to_string())?;
    let path = directory.join("transcriber");
    let spawned = (|| {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o700)
            .open(&path)?
            .write_all(include_bytes!(concat!(
                env!("OUT_DIR"),
                "/speaktrace-transcriber"
            )))?;
        Command::new(&path)
            .arg("--automatic")
            .env("SPEAKTRACE_PARENT_PID", std::process::id().to_string())
            .env("SPEAKTRACE_TRUSTED_INPUT_APPS", trusted)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
    })();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            remove_helper(&path);
            return Err(error.to_string());
        }
    };
    runtime.helper_path = Some(path);
    let stdout = child.stdout.take().expect("piped helper output");
    runtime.child = Some(child);
    runtime.status = Status::new("starting", "Checking microphone and speech permissions…");
    publish(app, &runtime);
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || consume(&app, run, stdout, db, gap));
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn launch(_: &tauri::AppHandle, _: &str, _: u64) -> Result<(), String> {
    Err("Automatic capture requires macOS 14.2 or later.".into())
}

fn consume(
    app: &tauri::AppHandle,
    run: u64,
    stdout: std::process::ChildStdout,
    mut db: rusqlite::Connection,
    gap: u64,
) {
    let state = app.state::<Automatic>();
    let mut tracker = SessionTracker::new(gap).expect("validated session gap");
    let mut epoch = None;
    let mut session = None;
    let mut terminal = Status::new("error", "The microphone helper exited unexpectedly.");
    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        let Ok(event) = serde_json::from_str::<std::collections::HashMap<String, String>>(&line)
        else {
            break;
        };
        let field = |key| event.get(key).map(String::as_str).unwrap_or("");
        let Ok(mut runtime) = state.0.lock() else {
            return;
        };
        if runtime.run != run || runtime.child.is_none() {
            return;
        }
        match field("kind") {
            "status" => {
                let name = field("status");
                if matches!(name, "error" | "paused" | "off") {
                    terminal = Status::new(name, field("detail"));
                    break;
                }
                if !matches!(
                    name,
                    "starting" | "armed" | "capturing" | "finishing" | "consent"
                ) {
                    break;
                }
                let token = (name == "consent").then(|| format!("{run}:{}", field("generation")));
                let new_prompt = token.is_some() && token != runtime.status.consent_token;
                runtime.status = Status::new(name, field("detail"));
                runtime.status.consent_token = token;
                publish(app, &runtime);
                if new_prompt {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = app.run_on_main_thread(move || {
                            let _ = window.show();
                            let _ = window.request_user_attention(Some(
                                tauri::UserAttentionType::Informational,
                            ));
                        });
                    }
                }
            }
            "segment" if matches!(runtime.status.state.as_str(), "capturing" | "finishing") => {
                let times = (
                    field("start_ms").parse::<u64>(),
                    field("end_ms").parse::<u64>(),
                );
                let (Ok(started_ms), Ok(ended_ms)) = times else {
                    break;
                };
                let next_epoch = field("epoch").to_owned();
                if epoch.as_ref() != Some(&next_epoch) {
                    epoch = Some(next_epoch);
                    tracker = SessionTracker::new(gap).expect("validated session gap");
                    session = None;
                }
                let Ok(group) = tracker.assign(Segment {
                    started_ms,
                    ended_ms,
                }) else {
                    break;
                };
                let existing = session
                    .filter(|(previous, _)| *previous == group)
                    .map(|(_, id)| id);
                match history::insert_captured(
                    &mut db,
                    history::CapturedSegment {
                        start: field("start"),
                        end: field("end"),
                        text: field("text"),
                        app_name: event.get("app_name").map(String::as_str),
                        app_bundle_id: event.get("app_bundle_id").map(String::as_str),
                    },
                    existing,
                ) {
                    Ok(id) => {
                        session = Some((group, id));
                        let _ = app.emit("history-changed", ());
                    }
                    Err(_) => {
                        terminal = Status::new(
                            "error",
                            "Could not save an automatic transcript. Capture stopped.",
                        );
                        break;
                    }
                }
            }
            _ => break,
        }
    }
    let _ = stop(app, terminal, Some(run));
}

fn stop(app: &tauri::AppHandle, target: Status, run: Option<u64>) -> Result<(), String> {
    let state = app.state::<Automatic>();
    let mut runtime = state.0.lock().map_err(|e| e.to_string())?;
    if run.is_some_and(|id| id != runtime.run || runtime.child.is_none()) {
        return Ok(());
    }
    if runtime.child.is_none() && target.state == "paused" {
        return Ok(());
    }
    if let Some(mut child) = runtime.child.take() {
        runtime.status = Status::new("stopping", "Releasing the microphone…");
        publish(app, &runtime);
        let result = child.try_wait().and_then(|exited| {
            if exited.is_none() {
                if let Err(error) = child.kill() {
                    if child.try_wait()?.is_none() {
                        return Err(error);
                    }
                }
                child.wait()?;
            }
            Ok(())
        });
        if let Err(error) = result {
            runtime.child = Some(child);
            runtime.status = Status::new(
                "stopping",
                "Microphone release could not be verified. Try Stop again.",
            );
            publish(app, &runtime);
            return Err(error.to_string());
        }
    }
    if let Some(path) = runtime.helper_path.take() {
        remove_helper(&path);
    }
    runtime.status = target;
    publish(app, &runtime);
    Ok(())
}

fn remove_helper(path: &std::path::Path) {
    let _ = std::fs::remove_file(path);
    if let Some(directory) = path.parent() {
        let _ = std::fs::remove_dir(directory);
    }
}

pub fn shutdown(app: &tauri::AppHandle) {
    // Exit runs on the main thread. A contended lock must not delay exit.
    // The helper also watches the parent process and exits if the parent dies.
    let state = app.state::<Automatic>();
    if let Ok(mut runtime) = state.0.try_lock() {
        if let Some(child) = runtime.child.as_mut() {
            let _ = child.kill();
        }
        if let Some(path) = runtime.helper_path.take() {
            remove_helper(&path);
        }
    };
}

pub fn pause_from_tray(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = stop(&app, Status::new("paused", ""), None);
    });
}

#[tauri::command]
pub async fn stop_automatic(app: tauri::AppHandle, pause: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        stop(
            &app,
            Status::new(if pause { "paused" } else { "off" }, ""),
            None,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn confirm_automatic(app: tauri::AppHandle, token: String) -> Result<(), String> {
    let state = app.state::<Automatic>();
    let mut runtime = state.0.lock().map_err(|e| e.to_string())?;
    if runtime.status.consent_token.as_deref() != Some(&token) {
        return Err("The microphone activity changed. Review the current prompt.".into());
    }
    let generation = token
        .split_once(':')
        .and_then(|(_, value)| value.parse::<u64>().ok())
        .ok_or("Invalid confirmation.")?;
    let input = runtime
        .child
        .as_mut()
        .and_then(|child| child.stdin.as_mut())
        .ok_or("Capture has stopped.")?;
    writeln!(input, "confirm {generation}").map_err(|e| e.to_string())
}
