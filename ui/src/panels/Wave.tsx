import { useEffect, useState } from "react";
import { wave } from "../hooks";

/** The loudness of a sound, drawn once per file. */
export function Wave({ args }: { args: object }) { const [d, set] = useState(""); const k = JSON.stringify(args); useEffect(() => { let on = true; wave(args).then((v) => { if (!on) return; const n = 90; let s = ""; for (let i = 0; i < n; i++) { let m = 0; for (let j = Math.floor((i * v.length) / n); j < ((i + 1) * v.length) / n; j++) m = Math.max(m, v[j] ?? 0); const h = Math.max(0.5, (m / 255) ** 1.3 * 14); s += `M${i * 2 + 1} ${16 - h}V${16 + h}`; } set(s); }).catch(() => {}); return () => { on = false; }; }, [k]); return <svg className="wave" viewBox="0 0 180 32" preserveAspectRatio="none" aria-hidden><path d={d} /></svg>; }
