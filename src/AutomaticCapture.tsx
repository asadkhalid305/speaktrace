import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type CaptureStatus = { state: string; detail: string; consent_token: string | null };

const labels: Record<string, string> = {
  off: "Automatic capture off",
  starting: "Starting automatic capture",
  armed: "Waiting for microphone activity",
  consent: "Possible meeting · microphone off",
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
  const [acknowledged, setAcknowledged] = useState(false);
  const startupChecked = useRef(false);
  const [trustedApps, setTrustedApps] = useState("");
  const [gapMinutes, setGapMinutes] = useState("5");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [approved, setApproved] = useState<string | null>(null);
  const active = status && !["off", "paused", "error"].includes(status.state);
  useEffect(() => {
    if (!status || startupChecked.current) return;
    startupChecked.current = true;
    const stored = localStorage.getItem("speaktrace-auto-start");
    if (!stored || status.state !== "off") return;
    try {
      const config = JSON.parse(stored) as { trustedApps: string; gapMinutes: number };
      setAcknowledged(true);
      setTrustedApps(config.trustedApps);
      setGapMinutes(String(config.gapMinutes));
      setBusy(true);
      void invoke("start_automatic", { acknowledged: true, ...config })
        .catch((reason) => setError(`Could not start automatic capture: ${String(reason)}`))
        .finally(() => setBusy(false));
    } catch { setError("Automatic capture settings could not be read. Enable it again."); }
  }, [status]);
  async function send(command: string, args: Record<string, unknown> = {}) {
    setBusy(true);
    setError("");
    try {
      await invoke(command, args);
      if (command === "start_automatic") {
        localStorage.setItem("speaktrace-auto-start", JSON.stringify({ trustedApps, gapMinutes: Number(gapMinutes) }));
      } else if (command === "stop_automatic" && args.pause === false) {
        localStorage.removeItem("speaktrace-auto-start");
      }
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
        {status?.detail && <p>{status.detail}</p>}
      </div>
      {status?.consent_token && (
        <p>SpeakTrace will wait for your confirmation. If you’re in a meeting, ask everyone for consent before continuing.</p>
      )}
      {!active && status && (
        <div className="automatic-settings">
          <label>
            <input type="checkbox" checked={acknowledged} onChange={(event) => setAcknowledged(event.target.checked)} />
            I understand the microphone can pick up other voices and some meetings may go undetected. Automatic capture will start when SpeakTrace opens until I turn it off.
          </label>
          <label>
            Apps trusted for solo use (optional)
            <input type="text" value={trustedApps} onChange={(event) => setTrustedApps(event.target.value)} placeholder="Comma-separated app bundle IDs" />
          </label>
          <small>Only list apps you use for solo speech. Leave this blank to confirm each new microphone activity episode.</small>
          <label>
            Start a new session after this many idle minutes
            <input type="number" min={1} max={60} value={gapMinutes} onChange={(event) => setGapMinutes(event.target.value)} />
          </label>
        </div>
      )}
      <div className="automatic-actions">
        {active ? (
          <>
            {status.consent_token && (
              <button className="banner-action" disabled={busy || approved === status.consent_token} onClick={async () => {
                if (await send("confirm_automatic", { token: status.consent_token })) setApproved(status.consent_token);
              }}>I’m alone or have consent</button>
            )}
            <button className="banner-action" disabled={busy || status.state === "stopping"} onClick={() => void send("stop_automatic", { pause: true })}>Pause</button>
            <button className="banner-action" disabled={busy} onClick={() => void send("stop_automatic", { pause: false })}>Turn off</button>
          </>
        ) : status && (
          <button className="banner-action" disabled={busy || sampleActive || !acknowledged || !gapMinutes}
            onClick={() => void send("start_automatic", { acknowledged, trustedApps, gapMinutes: Number(gapMinutes) })}>
            {status.state === "paused" ? "Resume automatic capture" : "Enable automatic capture"}
          </button>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
