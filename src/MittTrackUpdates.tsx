import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export type Build = { id: number; number: number; sha: string };
type Receipt = { dates: (number | null)[]; id?: number; number?: number; installed: number };
const autoKey = "mitttrack.checkOnOpen";

function remaining(seconds: number | null, now: number) {
  if (!seconds) return "Date unavailable";
  const mins = Math.ceil((seconds * 1000 - now) / 60000);
  if (mins <= 0) return "Expired";
  if (mins < 60) return mins + "m left";
  const hours = Math.floor(mins / 60);
  return (hours >= 24 ? Math.floor(hours / 24) + "d " : "") + hours % 24 + "h left";
}

export function MittTrackUpdates({deviceKey, busy, ready, install, revision}: {
  deviceKey: string; busy: boolean; ready: boolean; install: (b: Build) => void; revision: number;
}) {
  const [build, setBuild] = useState<Build>();
  const [error, setError] = useState("");
  const [checking, setChecking] = useState(false);
  const [auto, setAuto] = useState(localStorage.getItem(autoKey) === "yes");
  const [now, setNow] = useState(Date.now);
  const [receipt, setReceipt] = useState<Receipt>();
  useEffect(() => {
    try { setReceipt(JSON.parse(localStorage.getItem(deviceKey) || "null")); }
    catch { setReceipt(undefined); }
    setNow(Date.now());
  }, [deviceKey, revision]);
  async function check() {
    setChecking(true);
    setError("");
    try { setBuild(await invoke<Build>("latest_mitttrack")); }
    catch (e) { setError(String(e)); setBuild(undefined); }
    finally { setChecking(false); }
  }
  useEffect(() => {
    if (auto) void check();
    const timer = window.setInterval(() => setNow(Date.now()), 60000);
    return () => clearInterval(timer);
  }, [auto]);
  const same = build && receipt?.id === build.id;
  const due = receipt?.dates.some(date => date && date * 1000 - now <= 86400000);
  return <section className="wb-card mt-update">
    <div className="mt-row"><h2>MittTrack</h2>
      <button disabled={checking || busy} onClick={() => void check()}>{checking ? "Checking…" : "Check for updates"}</button>
    </div>
    {receipt ? <>
      <p>Last successful install · {receipt.number ? "Build #" + receipt.number : "Local IPA"} · {new Date(receipt.installed).toLocaleString()}</p>
      <div className="mt-row">{["iPhone", "Apple Watch"].map((name,i) =>
        <div className="mt-date" key={name}>{name}<strong>{remaining(receipt.dates[i], now)}</strong>
          {receipt.dates[i] ? new Date(Number(receipt.dates[i])*1000).toLocaleString() : ""}</div>)}</div>
      {due && <p className="wb-error" role="status">Renew now to keep both apps running.</p>}
    </> : <p>{deviceKey ? "Profile dates appear after your first install with this version." : "Select your iPhone to see the last installation."}</p>}
    {build && <div className="mt-row"><p>{same ? "Last installed" : "Latest successful"} · #{build.number} · {build.sha.slice(0,7)}</p>
      <button className="wb-primary" disabled={!ready || busy || checking} onClick={() => install(build)}>{same ? "Renew both apps" : "Install latest build"}</button></div>}
    {build && !ready && <p>Connect your phone and sign in to install.</p>}
    {error && <p className="wb-error" role="alert">{error}</p>}
    <label><input type="checkbox" checked={auto} onChange={e => {
      localStorage.setItem(autoKey,e.target.checked ? "yes" : "no"); setAuto(e.target.checked);
    }}/> Check on launch using GitHub CLI</label>
  </section>;
}
