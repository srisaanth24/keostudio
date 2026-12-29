import { Download } from "lucide-react";
import { useEffect, useState } from "react";
import { call } from "../api";
import { fail, put, refreshLibrary, task, useApp } from "../hooks";
import { Btn } from "../ui";

/** What the speech models can listen to. Indian languages first. */
export const INDIAN: [string, string][] = [["ta", "Tamil  தமிழ்"], ["hi", "Hindi  हिन्दी"], ["te", "Telugu  తెలుగు"], ["ml", "Malayalam  മലയാളം"], ["kn", "Kannada  ಕನ್ನಡ"], ["bn", "Bengali  বাংলা"], ["mr", "Marathi  मराठी"], ["gu", "Gujarati  ગુજરાતી"], ["pa", "Punjabi  ਪੰਜਾਬੀ"], ["ur", "Urdu  اردو"], ["as", "Assamese  অসমীয়া"], ["ne", "Nepali  नेपाली"], ["sa", "Sanskrit  संस्कृतम्"]];
export const SPOKEN: [string, string][] = [["", "Detect"], ...INDIAN, ["en", "English"], ["si", "Sinhala"], ["es", "Spanish"], ["fr", "French"], ["de", "German"], ["it", "Italian"], ["pt", "Portuguese"], ["ja", "Japanese"], ["ko", "Korean"], ["zh", "Chinese"], ["ar", "Arabic"], ["id", "Indonesian"], ["ru", "Russian"], ["tr", "Turkish"]];
export const isIndian = (l: string) => INDIAN.some((x) => x[0] === l);
/** Languages that can also be written in English letters. */
export const canLatin = (l: string) => isIndian(l) && l !== "ur";
export const latinName = (l: string) => (l === "ta" ? "Tanglish" : l === "hi" ? "Hinglish" : "English letters");

const useAdding = () => useApp((s) => s.status?.tasks.find((t) => t.kind === "translator" && t.state === "running"));
/** The offline translator: adds itself once, and says how far it is. */
export function Translator({ always }: { always?: boolean }) {
  const ready = useApp((s) => s.lib?.translator), t = useAdding(), [m, setM] = useState<any>(null);
  useEffect(() => { let live = true; call("translator").then((v) => live && setM(v)).catch(() => {}); return () => { live = false; }; }, [ready, !!t]);
  useEffect(() => { if (!t && m?.ready && !ready) refreshLibrary().catch(fail); }, [t, m, ready]);
  if (ready) return always ? <div className="better on"><b>Offline translator is ready</b><p>102 languages. Nothing leaves your computer.</p><Btn kind="quiet" onClick={() => put({ modal: { kind: "confirm", title: "Remove the offline translator?", text: "This frees 1.35 GB. Captions can then only be translated by an AI provider or through KEO MCP. You can add it again.", yes: "Remove", run: () => call("translator_remove").then(refreshLibrary).catch(fail) } })}>Remove</Btn></div> : null;
  if (!m?.supported) return null;
  return <div className="better"><b>{t ? "Adding the offline translator" : "Offline translator"}</b><p>{t ? `${Math.round(t.progress * 100)}% of 1.35 GB. You can keep editing. Translation works as soon as it is here.` : "Translates captions into 102 languages on this computer, free and private."}</p>
    {t ? <div className="row"><progress max={1} value={t.progress} aria-label="Download" /><Btn kind="quiet" onClick={() => call("task_cancel", { id: t.id }).catch(fail)}>Stop</Btn></div> : <Btn onClick={() => task("translator_get")}><Download size={13} />{m.part > 0 ? `Continue (${Math.round((m.part / m.bytes) * 100)}% done)` : "Add it, 1.35 GB once"}</Btn>}{!t && <small>{m.name}, from {m.from}. Apache 2.0 licence.</small>}</div>;
}
