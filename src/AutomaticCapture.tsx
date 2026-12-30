import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type CaptureStatus = { state: string; detail: string };

const labels: Record<string, string> = {
  off: "Automatic capture off",
  starting: "Starting automatic capture",
  armed: "Waiting for microphone activity",
  capturing: "Listening on the selected microphone",
  stopping: "Releasing the microphone",
  finishing: "Finishing transcript · microphone off",
  paused: "Automatic capture paused",
  error: "Automatic capture stopped",
};

export function useAutomaticCapture() {
  const [status, setStatus] = useState<CaptureStatus | null>(null);
  useEffect(() => {
    let disposed = false;
    let receivedEvent = false;
    let unsubscribe: (() => void) | undefined;
    void listen<CaptureStatus>("automatic-status", ({ payload }) => {
      receivedEvent = true;
      if (!disposed) setStatus(payload);
    }).then(async (remove) => {
      if (disposed) { remove(); return; }
      unsubscribe = remove;
      const current = await invoke<CaptureStatus>("automatic_status");
      if (!disposed && !receivedEvent) setStatus(current);
    }).catch(() => {});
    return () => { disposed = true; unsubscribe?.(); };
  }, []);
  return status;
}

export function AutomaticCapture({ status, sampleActive }: {
  status: CaptureStatus | null;
  sampleActive: boolean;
}) {
  const startupChecked = useRef(false);
  const [gapMinutes, setGapMinutes] = useState("5");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const active = status && !["off", "paused", "error"].includes(status.state);
  useEffect(() => {
    if (!status || startupChecked.current) return;
    startupChecked.current = true;
    if (status.state !== "off") return;
    setBusy(true);
    void invoke("start_automatic", { acknowledged: true, trustedApps: "", gapMinutes: 5 })
      .catch((reason) => setError(`Could not start automatic capture: ${String(reason)}`))
      .finally(() => setBusy(false));
  }, [status]);
  async function send(command: string, args: Record<string, unknown> = {}) {
    setBusy(true);
    setError("");
    try {
      await invoke(command, args);
      return true;
    } catch (reason) {
      setError(String(reason));
      return false;
    } finally { setBusy(false); }
  }

  return (
    <section className="settings-section automatic-panel" aria-label="Automatic capture">
      <div className="section-heading">
        <h2>Automatic capture</h2>
        <p role="status">{status ? labels[status.state] ?? "Status unavailable" : "Status unavailable"}</p>
        {status?.detail && status.detail.replace(/[.\s]+$/, "") !== (labels[status.state] ?? "").replace(/[.\s]+$/, "") && <p>{status.detail}</p>}
      </div>
      {!active && status && (
        <div className="automatic-settings">
          <label>Start a new session after this many idle minutes
            <input type="number" min={1} max={60} value={gapMinutes} onChange={(event) => setGapMinutes(event.target.value)} />
          </label>
        </div>
      )}
      <div className="automatic-actions">
        {active ? (
          <>
            <button className="banner-action" disabled={busy || status.state === "stopping"} onClick={() => void send("stop_automatic", { pause: true })}>Pause</button>
          </>
        ) : status && (
          <button className="banner-action" disabled={busy || sampleActive || !gapMinutes}
            onClick={() => void send("start_automatic", { acknowledged: true, trustedApps: "", gapMinutes: Number(gapMinutes) })}>
            {status.state === "paused" ? "Resume automatic capture" : "Enable automatic capture"}
          </button>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
