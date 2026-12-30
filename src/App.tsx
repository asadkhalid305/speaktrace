import { useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AutomaticCapture, useAutomaticCapture } from "./AutomaticCapture";
import { filterHistory, type HistoryPeriod } from "./historyFilters";
import {
  AudioLines,
  BookOpenText,
  ChevronDown,
  CircleHelp,
  Command,
  History,
  MicOff,
  Settings2,
  ShieldCheck,
  Sparkles,
} from "lucide-react";

type Section = "history" | "settings";
type HistoryEntry = { id: number; recorded_at: string; text: string; session_id: number | null; app_name: string | null; app_bundle_id: string | null };
type Sample = { recorded_at: string; text: string; elapsed_seconds: string; helper_cpu_seconds: string; helper_peak_bytes: string };

function wordErrorRate(reference: string, actual: string): number | null {
  const words = (value: string) => value.toLocaleLowerCase().match(/[\p{L}\p{N}]+(?:['’][\p{L}\p{N}]+)*/gu) ?? [];
  const expected = words(reference);
  const observed = words(actual);
  if (!expected.length) return null;
  let previous = Array.from({ length: observed.length + 1 }, (_, index) => index);
  for (let i = 0; i < expected.length; i++) {
    const current = [i + 1];
    for (let j = 0; j < observed.length; j++) {
      current.push(Math.min(current[j] + 1, previous[j + 1] + 1, previous[j] + (expected[i] === observed[j] ? 0 : 1)));
    }
    previous = current;
  }
  return (previous[observed.length] / expected.length) * 100;
}

export default function App() {
  const [section, setSection] = useState<Section>("history");
  const [message, setMessage] = useState("");
  const [requesting, setRequesting] = useState(false);
  const [backendStatus, setBackendStatus] = useState<string | null>(null);
  const [stopping, setStopping] = useState(false);
  const automatic = useAutomaticCapture();
  const automaticActive = automatic && !["off", "paused", "error"].includes(automatic.state);
  const recording = requesting || backendStatus === "sample_in_progress";

  useEffect(() => {
    let mounted = true;
    async function refresh() {
      try {
        const status = await invoke<string>("capture_status");
        if (mounted) setBackendStatus(status);
      } catch {
        if (mounted) setBackendStatus(null);
      }
    }
    void refresh();
    const timer = window.setInterval(refresh, 500);
    return () => { mounted = false; window.clearInterval(timer); };
  }, []);
  const [sample, setSample] = useState<Sample | null>(null);
  const [reference, setReference] = useState("");
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  const [historyError, setHistoryError] = useState("");
  const [historyLoading, setHistoryLoading] = useState(true);
  const [search, setSearch] = useState("");
  const [exporting, setExporting] = useState(false);
  const [period, setPeriod] = useState<HistoryPeriod>("all");
  const visibleEntries = filterHistory(entries, search, period);
  const [saving, setSaving] = useState(false);
  const [savedId, setSavedId] = useState<number | null>(null);
  const saved = savedId !== null;
  const [deletingId, setDeletingId] = useState<number | null>(null);

  const historyRequest = useRef(0);
  async function loadHistory() {
    const request = ++historyRequest.current;
    try {
      const entries = await invoke<HistoryEntry[]>("list_history");
      if (request !== historyRequest.current) return;
      setEntries(entries);
      setHistoryError("");
    } catch (error) {
      if (request !== historyRequest.current) return;
      setHistoryError(`Could not load history: ${String(error)}`);
    } finally {
      if (request === historyRequest.current) setHistoryLoading(false);
    }
  }

  useEffect(() => {
    let disposed = false;
    let unsubscribe: (() => void) | undefined;
    void loadHistory();
    void listen("history-changed", () => { if (!disposed) void loadHistory(); }).then((remove) => {
      if (disposed) remove();
      else { unsubscribe = remove; void loadHistory(); }
    }).catch(() => {});
    return () => { disposed = true; unsubscribe?.(); };
  }, []);

  async function saveSample() {
    if (!sample || saving || saved) return;
    setSaving(true);
    try {
      const id = await invoke<number>("save_sample", { recordedAt: sample.recorded_at, text: sample.text });
      setSavedId(id);
      setMessage("Sample saved to local history.");
      await loadHistory();
    } catch (error) {
      setMessage(`Could not save sample: ${String(error)}`);
    } finally {
      setSaving(false);
    }
  }

  async function exportHistory() {
    setExporting(true);
    try {
      const written = await invoke<boolean>("export_history");
      if (written) setMessage("History exported. The file is a separate copy of your transcripts.");
    } catch (error) {
      setMessage(`Could not export history: ${String(error)}`);
    } finally {
      setExporting(false);
    }
  }

  async function deleteEntry(id: number) {
    if (!window.confirm("Delete this transcription from local history?")) return;
    setDeletingId(id);
    try {
      await invoke("delete_history_entry", { id });
      if (savedId === id) setSavedId(null);
      setMessage("Entry deleted from local history.");
      await loadHistory();
    } catch (error) {
      setHistoryError(`Could not delete entry: ${String(error)}`);
    } finally {
      setDeletingId(null);
    }
  }

  async function recordSample() {
    setRequesting(true);
    setMessage("");
    setSample(null);
    setSavedId(null);
    setReference("");
    try {
      setSample(await invoke<Sample>("transcribe_sample"));
    } catch (error) {
      setMessage(String(error));
    } finally {
      setRequesting(false);
      setStopping(false);
    }
  }

  async function stopSample() {
    // Commit the feedback before starting the native request so the click is visible immediately.
    flushSync(() => setStopping(true));
    try {
      await invoke("stop_sample");
    } catch (error) {
      setMessage(String(error));
      setStopping(false);
    }
  }

  async function checkStatus() {
    try {
      const status = await invoke<string>("capture_status");
      setMessage(status === "sample_in_progress" ? "A sample is in progress; continuous capture is not available." : status === "off" ? "Continuous capture is off. You can record a short sample below." : "Capture is paused.");
    } catch {
      setMessage("Open SpeakTrace in the desktop app to check capture status.");
    }
  }

  return (
    <main className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark"><AudioLines size={19} strokeWidth={2.2} /></div>
          <span>SpeakTrace</span>
          <button className="workspace-button" aria-label="Workspace menu"><ChevronDown size={14} /></button>
        </div>

        <div className="nav-label">YOUR SPACE</div>
        <nav className="navigation" aria-label="Main navigation">
          <button className={section === "history" ? "nav-item selected" : "nav-item"} onClick={() => setSection("history")}>
            <History size={17} /> <span>History</span>
          </button>
          <button className={section === "settings" ? "nav-item selected" : "nav-item"} onClick={() => setSection("settings")}>
            <Settings2 size={17} /> <span>Settings</span>
          </button>
        </nav>

        <div className="sidebar-bottom">
          <div className="privacy-card">
            <div className="privacy-icon"><ShieldCheck size={16} /></div>
            <div><strong>Private by design</strong><span>Your speech stays on this Mac.</span></div>
          </div>
          <button className="help-link"><CircleHelp size={16} /> About SpeakTrace</button>
          <div className="profile-row"><div className="avatar">A</div><div className="profile-copy"><strong>Personal journal</strong><span>Local workspace</span></div><Command size={15} className="profile-command" /></div>
        </div>
      </aside>

      <section className="main-panel">
        <header className="topbar">
          <div className="breadcrumb"><span>SpeakTrace</span><span className="slash">/</span><strong>{section === "history" ? "History" : "Settings"}</strong></div>
          <button className="capture-pill" onClick={automaticActive ? () => setSection("history") : checkStatus}><span className="status-dot" /> {stopping ? "Stopping sample" : recording ? "Sample in progress" : automaticActive ? automatic.state === "capturing" ? "Microphone listening" : "Automatic capture enabled" : backendStatus === null ? "Status unavailable" : "Capture off"} <ChevronDown size={14} /></button>
        </header>

        {section === "history" ? (
          <div className="content history-content">
            <AutomaticCapture status={automatic} sampleActive={recording} />
            <div className="page-heading">
              <div><div className="eyebrow">YOUR SPEAKING JOURNAL</div><h1>History</h1><p>Review your spoken English, one conversation at a time.</p></div>
              <label className="date-filter">Period <select aria-label="Filter history by date" value={period} onChange={(event) => setPeriod(event.target.value as HistoryPeriod)}><option value="all">All time</option><option value="today">Today</option><option value="week">Last 7 days</option></select></label>
            </div>
            <details className="manual-sample"><summary>Record a manual sample</summary>
            <div className="capture-banner">
              <div className="banner-icon"><MicOff size={20} /></div>
              <div className="banner-copy"><div className="banner-title">Try a local transcription</div><p>{recording ? stopping ? "Stopping the microphone and finishing the transcription…" : "Waiting for permissions or recording a 10-second sample, then transcribing locally." : "Record a 10-second sample and transcribe it on this Mac. The microphone can pick up other people; only record with appropriate consent, and avoid meetings."}</p></div>
              {recording ? <button className="banner-action" onClick={stopSample} disabled={backendStatus !== "sample_in_progress" || stopping}>{stopping ? "Stopping…" : backendStatus !== "sample_in_progress" ? "Preparing…" : "Stop sample"}</button> : <button className="banner-action" onClick={recordSample} disabled={backendStatus === null || !!automaticActive}>Record sample <span>→</span></button>}
            </div>
            {message && <div className="status-message" role="status">{message}</div>}
            {sample && <div className="sample-result"><strong>Your transcription</strong><p>{sample.text}</p><small>{saved ? "Saved to local history." : "This sample is not saved yet."} Recognition may contain mistakes.</small><div><button className="banner-action save-action" onClick={saveSample} disabled={saving || saved}>{saved ? "Saved" : saving ? "Saving…" : "Save to history"}</button></div>
              <div className="sample-metrics"><strong>Sample measurements</strong><p>Elapsed: {sample.elapsed_seconds} s · Helper CPU time: {sample.helper_cpu_seconds} s · Helper peak memory: {(Number(sample.helper_peak_bytes) / 1048576).toFixed(1)} MB</p><small>These measurements cover the helper process only. macOS speech services and the desktop app use additional resources.</small></div>
              <label className="reference-label" htmlFor="reference">What did you actually say? <span>Optional — used only for this comparison</span></label>
              <textarea id="reference" value={reference} onChange={(event) => setReference(event.target.value)} placeholder="Type the exact words you said" rows={2} />
              {wordErrorRate(reference, sample.text) !== null && <p>Word error rate: {wordErrorRate(reference, sample.text)!.toFixed(0)}% <small>(lower is better; ignores case and punctuation)</small></p>}
            </div>}
            </details>
            <div className="history-controls"><label htmlFor="history-search">Search saved transcripts</label><div><input id="history-search" type="search" value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Search words or phrases" /><button className="banner-action" onClick={exportHistory} disabled={exporting || historyLoading || !!historyError || entries.length === 0}>{exporting ? "Exporting…" : "Export all as JSON"}</button></div><small>Export creates a separate copy; your chosen folder may sync or be backed up.</small></div>
            <div className="list-header"><span>RECENT ACTIVITY</span><span>{historyLoading ? "LOADING…" : `${visibleEntries.length} ${visibleEntries.length === 1 ? "ENTRY" : "ENTRIES"}`}</span></div>
            {historyError && <div className="status-message" role="alert">{historyError} <button onClick={loadHistory}>Retry</button></div>}
            {visibleEntries.length > 0 && <div className="history-list">{visibleEntries.map((entry, index) => (
              <div key={entry.id}>
                {entry.session_id !== null && entry.session_id !== visibleEntries[index - 1]?.session_id && (
                  <h3 className="history-session">Session {entry.session_id}</h3>
                )}
                <article className="history-entry">
                  <div className="history-entry-heading">
                    <time dateTime={entry.recorded_at}>{new Date(entry.recorded_at).toLocaleString()}</time>
                    <button onClick={() => deleteEntry(entry.id)} disabled={deletingId !== null}>Delete</button>
                  </div>
                  {(entry.app_name || entry.app_bundle_id) && (
                    <small className="history-context">Foreground app: {entry.app_name || entry.app_bundle_id}</small>
                  )}
                  <p>{entry.text}</p>
                </article>
              </div>
            ))}</div>}
            {!historyLoading && !historyError && entries.length > 0 && visibleEntries.length === 0 && <p className="no-results">No transcripts match your search and date filter.</p>}
            {!historyLoading && !historyError && entries.length === 0 && <div className="empty-state">
              <div className="empty-illustration"><div className="empty-orbit orbit-one" /><div className="empty-orbit orbit-two" /><div className="empty-center"><BookOpenText size={23} /></div><div className="spark spark-one"><Sparkles size={14} /></div><div className="spark spark-two">✦</div></div>
              <h2>A little space for your words</h2>
              <p>Save a sample to see its transcription and recording time here.</p>
              <div className="empty-note"><span className="note-dot" /> {recording ? "Sample in progress" : automaticActive ? "Check automatic capture above" : backendStatus === null ? "Capture status unavailable" : "No audio is being recorded"}</div>
            </div>}
            <footer className="page-foot"><span>SpeakTrace keeps your journal on this device.</span><span>Manual journal</span></footer>
          </div>
        ) : (
          <div className="content settings-content">
            <div className="page-heading"><div><div className="eyebrow">MAKE IT YOURS</div><h1>Settings</h1><p>Choose how SpeakTrace works on this Mac.</p></div></div>
            <div className="settings-section"><div className="section-heading"><h2>Capture</h2><p>Manage automatic capture and record samples from History.</p></div><div className="setting-row"><div><strong>Speech capture</strong><span>A short sample asks for microphone and speech recognition permission.</span></div><span className="coming-soon">10-second sample available</span></div><div className="setting-row"><div><strong>Save raw audio</strong><span>Raw audio will stay off by default.</span></div><span className="setting-value">Off by default</span></div></div>
            <div className="settings-section"><div className="section-heading"><h2>Privacy</h2><p>Your journal is designed to stay local.</p></div><div className="setting-row"><div><strong>Storage location</strong><span>Saved transcripts are stored in the app’s local data folder on this Mac.</span></div><span className="setting-value local-value"><ShieldCheck size={15} /> On this device</span></div></div>
          </div>
        )}
      </section>
    </main>
  );
}
