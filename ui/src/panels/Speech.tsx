import { Download } from "lucide-react";
import { useEffect, useState } from "react";
import { call } from "../api";
import { fail, put, task, useApp } from "../hooks";
import { Btn } from "../ui";

/** What the speech models can listen to. Indian languages first. */
export const INDIAN: [string, string][] = [["ta", "Tamil  தமிழ்"], ["hi", "Hindi  हिन्दी"], ["te", "Telugu  తెలుగు"], ["ml", "Malayalam  മലയാളം"], ["kn", "Kannada  ಕನ್ನಡ"], ["bn", "Bengali  বাংলা"], ["mr", "Marathi  मराठी"], ["gu", "Gujarati  ગુજરાતી"], ["pa", "Punjabi  ਪੰਜਾਬੀ"], ["ur", "Urdu  اردو"], ["as", "Assamese  অসমীয়া"], ["ne", "Nepali  नेपाली"], ["sa", "Sanskrit  संस्कृतम्"]];
export const SPOKEN: [string, string][] = [["", "Detect"], ...INDIAN, ["en", "English"], ["si", "Sinhala"], ["es", "Spanish"], ["fr", "French"], ["de", "German"], ["it", "Italian"], ["pt", "Portuguese"], ["ja", "Japanese"], ["ko", "Korean"], ["zh", "Chinese"], ["ar", "Arabic"], ["id", "Indonesian"], ["ru", "Russian"], ["tr", "Turkish"]];
export const isIndian = (l: string) => INDIAN.some((x) => x[0] === l);
/** Languages that can also be written in English letters. */
export const canLatin = (l: string) => isIndian(l) && l !== "ur";
export const latinName = (l: string) => (l === "ta" ? "Tanglish" : l === "hi" ? "Hinglish" : "English letters");

/** Offers the larger speech model, says what it costs, and shows how far the download is. */
export function Better({ lang, always }: { lang: string; always?: boolean }) {
  const ready = useApp((s) => s.lib?.better_captions), t = useApp((s) => s.status?.tasks.find((t) => t.kind === "speech_model" && t.state === "running")), [part, setPart] = useState(0);
  useEffect(() => { if (!ready && !t) call("speech_model").then((v) => setPart(v.part)).catch(() => {}); }, [ready, !!t]);
  if (ready) return always ? <div className="better on"><b>Better captions are on</b><p>Every language is heard with the larger model.</p><Btn kind="quiet" onClick={() => put({ modal: { kind: "confirm", title: "Remove better captions?", text: "This frees 574 MB. Captions go back to the smaller model, which is weaker in Indian languages. You can download it again.", yes: "Remove", run: () => call("speech_model_remove").then(() => import("../hooks").then((h) => h.refreshLibrary())).catch(fail) } })}>Remove</Btn></div> : null;
  if (!t && !always && !isIndian(lang) && lang !== "") return null;
  return <div className="better"><b>Better captions for Tamil, Hindi and more</b><p>{t ? `Downloading… ${Math.round(t.progress * 100)}% of 574 MB. You can keep editing.` : isIndian(lang) && lang !== "ta" ? "The small model that comes with KEO cannot write this language well. This larger one can." : "A larger speech model that is much more accurate in Indian languages. It runs on this computer."}</p>
    {t ? <div className="row"><progress max={1} value={t.progress} /><Btn kind="quiet" onClick={() => call("task_cancel", { id: t.id }).catch(fail)}>Stop</Btn></div> : <Btn onClick={() => task("speech_model_get")}><Download size={13} />{part > 0 ? `Continue download (${Math.round((part / 574041195) * 100)}% done)` : "Download once, 574 MB"}</Btn>}{!t && <small>Whisper Large v3 Turbo, from huggingface.co. Free. Slower than the small model.</small>}</div>;
}
