import { getCurrentWindow } from "@tauri-apps/api/window";
import { Circle, Mic, MonitorDot, Square } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { call, inApp, mac, minimize, PC, privacy } from "./api";
import { app, fail, now, poll, project, put, setting, toast, useApp } from "./hooks";
import { clock, type Recording } from "./types";
import { Btn, cx, Modal, Row, Select, Tabs, Toggle } from "./ui";

type Kind = "voice" | "screen";
type Info = { mics: { name: string; usual: boolean }[]; screens: { id: number; name: string }[]; mic: "ready" | "ask" | "denied"; screen: "ready" | "ask" | "denied"; clicks: boolean };
type Choice = { mic: string; play: boolean; mute: boolean; place: boolean; count: number; sound: boolean; pointer: boolean; clicks: boolean; hide: boolean };
const USUAL: Choice = { mic: "", play: true, mute: true, place: true, count: 3, sound: true, pointer: true, clicks: false, hide: true };

export const openRecord = (what: Kind) => { if (!project()) return; if (app().status?.recording) return toast("A recording is already running"); put({ modal: { kind: "record", what } }); };
/** The window was put away for a screen recording, so coming back to it means "stop". */
let away = false;

function Level({ value }: { value: number }) {
  // Decibels, because that is how loudness is heard: -54 dB is empty, 0 dB is full.
  const db = value > 0 ? 20 * Math.log10(value) : -90, k = Math.min(1, Math.max(0, (db + 54) / 54));
  return <span className={cx("level", db > -1.5 && "hot")} role="meter" aria-label="Microphone level" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(k * 100)}><i style={{ width: `${k * 100}%` }} /></span>;
}

export function RecordDialog({ kind }: { kind: Kind }) {
  const saved = useApp((s) => s.settings.record), [k, setK] = useState<Kind>(kind), [o, setO] = useState<Choice>({ ...USUAL, ...saved }), [info, setInfo] = useState<Info | null>(null), [screen, setScreen] = useState("1"), [level, setLevel] = useState(0), [bad, setBad] = useState(""), [busy, setBusy] = useState(false);
  const set = (v: Partial<Choice>) => setO((x) => ({ ...x, ...v })), shut = () => put({ modal: null });
  const load = () => call<Info>("record_info").then(setInfo).catch(fail);
  // Asked for in the system's settings, the answer may change while this window is open.
  useEffect(() => { load(); addEventListener("focus", load); return () => removeEventListener("focus", load); }, []);
  // A microphone that is no longer connected falls back to the usual one.
  const mic = info?.mics.some((m) => m.name === o.mic) ? o.mic : "", usesMic = k === "voice" || o.sound, hears = usesMic && info?.mic === "ready" && !!info.mics.length;
  useEffect(() => {
    if (!hears) { setLevel(0); return; }
    let on = true, t = 0; setBad("");
    const ask = async () => { try { const v = await call("record_level", { mic }); if (on) { setLevel(v.level); t = window.setTimeout(ask, 80); } } catch (e) { if (on) { setBad(String(e)); setLevel(0); } } };
    ask();
    return () => { on = false; clearTimeout(t); call("record_level").catch(() => {}); };
  }, [hears, mic]);
  const allow = async (what: "mic" | "screen") => { setBusy(true); try { setInfo(await call<Info>("record_allow", { what })); } catch (e) { fail(e); } setBusy(false); };
  const ready = !!info && (!usesMic || (info.mic === "ready" && info.mics.length > 0)) && (k === "voice" || info.screen === "ready");
  const go = async () => {
    setBusy(true); setting("record", o);
    try {
      await call("record_start", { kind: k, mic, sound: o.sound, screen: +screen, pointer: o.pointer, clicks: o.clicks && !!info?.clicks, count: o.count, play: o.play, mute: o.mute, place: o.place, start: Math.max(0, now()) });
      shut(); poll();
      away = k === "screen" && o.hide && inApp; if (away) minimize().catch(() => { away = false; });
    } catch (e) { fail(e); setBusy(false); }
  };
  const t = (key: keyof Choice, label: string, hint?: string) => <Row label={label} hint={hint}><Toggle label={label} on={!!o[key]} onChange={(v) => set({ [key]: v })} /></Row>;
  return <Modal title="Record" foot={<><Btn onClick={shut}>Cancel</Btn><Btn kind="main" disabled={!ready || busy} onClick={go}><Circle size={11} fill="currentColor" />Record</Btn></>}>
    <Tabs pills tabs={[["voice", "Voice"], ["screen", "Screen"]]} value={k} onChange={setK} />
    {!info ? <p className="mute rec-gap">Looking for microphones</p> : <div className="rec-gap">
      {k === "screen" && info.screen !== "ready" && <div className="rec-ask"><p><b>Allow screen recording</b>{mac ? "macOS asks you once. Turn on KEO Studio in System Settings, then quit and reopen KEO Studio." : "Allow KEO Studio to record the screen."}</p><div className="chips"><Btn kind="main" disabled={busy} onClick={() => allow("screen")}>Ask now</Btn><Btn onClick={() => privacy("screen").catch(fail)}>Open System Settings</Btn></div></div>}
      {k === "screen" && info.screens.length > 1 && <Row label="Screen"><Select label="Screen" value={screen} options={info.screens.map((s) => [String(s.id), s.name])} onChange={setScreen} /></Row>}
      {k === "screen" && t("sound", "Microphone")}
      {usesMic && info.mic === "ask" && <div className="rec-ask"><p><b>Allow the microphone</b>{mac ? "macOS asks you once." : "Your system asks you once."} Recordings stay on this {PC}.</p><div className="chips"><Btn kind="main" disabled={busy} onClick={() => allow("mic")}>Allow microphone</Btn></div></div>}
      {usesMic && info.mic === "denied" && <div className="rec-ask"><p><b>The microphone is turned off for KEO Studio</b>Turn it on in {mac ? "System Settings" : "your privacy settings"}, then come back here.</p><div className="chips"><Btn kind="main" onClick={() => privacy("mic").catch(fail)}>Open {mac ? "System Settings" : "Settings"}</Btn></div></div>}
      {usesMic && info.mic === "ready" && (info.mics.length ? <><Row label={k === "voice" ? "Microphone" : "Record from"}><Select label="Microphone" value={mic} options={[["", `System choice${info.mics.find((m) => m.usual) ? ` (${info.mics.find((m) => m.usual)!.name})` : ""}`], ...info.mics.map((m) => [m.name, m.name] as [string, string])]} onChange={(v) => set({ mic: v })} /></Row><Row label="Level"><Level value={level} /></Row>{bad && <p className="bad" role="alert">{bad}</p>}</> : <p className="mute">No microphone found. Connect one, then open this window again.</p>)}
      {k === "voice" ? <>{t("play", "Play the video", "The timeline plays from the playhead while you speak")}{o.play && t("mute", "Silence the video", "Stops your speakers from being recorded. Turn it off when you wear headphones.")}</> : <>{t("pointer", "Show the pointer")}{info.clicks && t("clicks", "Mark clicks")}{inApp && t("hide", "Hide KEO Studio", "KEO Studio goes to the Dock. Coming back to it stops the recording.")}</>}
      <Row label="Countdown"><Select label="Countdown" value={String(o.count)} options={[["0", "None"], ["3", "3 seconds"], ["5", "5 seconds"], ["10", "10 seconds"]]} onChange={(v) => set({ count: +v })} /></Row>
      {t("place", "Add to timeline", "At the playhead, on a track that is free there")}
      {k === "screen" && <p className="mute">{o.hide && inApp ? "Come back to KEO Studio to stop. " : ""}Sounds that play on this {PC} are not recorded.</p>}
    </div>}
  </Modal>;
}

/** Shown for as long as something is being recorded. */
export function RecordBar() {
  const on = useApp((s) => !!s.status?.recording), [r, setR] = useState<Recording | null>(null), latest = useRef<Recording | null>(null);
  const stop = () => call("record_stop").catch(fail);
  useEffect(() => {
    if (!on) { setR(null); latest.current = null; return; }
    let live = true, t = 0, off = () => {};
    const ask = async () => { const v = await call<Recording | null>("record_status").catch(() => latest.current); if (!live) return; latest.current = v; setR(v); if (v) t = window.setTimeout(ask, 80); else { away = false; poll(); } };
    ask();
    const back = () => { if (!away) return; away = false; if (latest.current?.phase === "recording") stop(); };
    if (inApp) getCurrentWindow().onFocusChanged((e) => { if (e.payload) back(); }).then((f) => (live ? (off = f) : f()));
    const key = (e: KeyboardEvent) => { if ((e.key === " " || e.key === "Escape") && !app().modal && !(e.target as HTMLElement).closest("input,textarea,select,.recbar")) { e.preventDefault(); e.stopPropagation(); stop(); } };
    addEventListener("keydown", key, true);
    return () => { live = false; clearTimeout(t); off(); removeEventListener("keydown", key, true); };
  }, [on]);
  if (!on || !r) return null;
  const discard = () => put({ modal: { kind: "confirm", title: "Discard this recording?", text: "What was recorded is deleted and cannot be brought back.", yes: "Discard", run: () => call("record_cancel").catch(fail) } });
  const counting = r.phase === "counting", saving = r.phase === "saving";
  return <div className="recbar" role="status">{counting && r.kind === "voice" && <strong className="count" key={Math.ceil(r.seconds)}>{Math.ceil(r.seconds)}</strong>}
    <span className={cx("recdot", r.phase === "recording" && "on")} />{r.kind === "voice" ? <Mic size={14} /> : <MonitorDot size={14} />}<b>{counting ? `Starting in ${Math.ceil(r.seconds)}` : saving ? "Saving" : r.phase === "opening" ? "Getting ready" : clock(r.seconds)}</b>
    {r.sound && !saving && <Level value={r.level} />}{!saving && (counting || r.phase === "opening" ? <Btn onClick={() => call("record_cancel").catch(fail)}>Cancel</Btn> : <><Btn kind="main" title="Stop (Space)" onClick={stop}><Square size={10} fill="currentColor" />Stop</Btn><Btn kind="quiet" onClick={discard}>Discard</Btn></>)}</div>;
}
