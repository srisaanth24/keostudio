import { useEffect, useState } from "react";
import { call } from "./api";
import { fail, put } from "./hooks";
import { Btn, Modal, Tabs } from "./ui";

export const MAKER = "KEO Library", RIGHTS = "© 2026 KEO Library. All rights reserved.";
const shut = () => put({ modal: null });
/** Who made KEO Studio, and where its papers are. Shown on the opening screen. */
export function Credits() {
  const [v, set] = useState(""); useEffect(() => { call("about").then((a) => set(a.version)).catch(() => {}); }, []);
  return <footer className="credits"><img src="./keo-library.webp" alt="KEO Library" /><div><b>KEO Studio is built by {MAKER}</b><p>{RIGHTS}{v && ` Version ${v}.`}</p></div><nav><button className="link" onClick={() => put({ modal: { kind: "news" } })}>What is new</button><button className="link" onClick={() => put({ modal: { kind: "help", page: "book" } })}>Guide book</button><button className="link" onClick={() => put({ modal: { kind: "keys" } })}>Shortcuts</button><button className="link" onClick={() => put({ modal: { kind: "rights" } })}>Rights and licences</button></nav></footer>;
}
export function News() {
  const [t, set] = useState(""); useEffect(() => { call("news").then((v) => set(v.text)).catch(fail); }, []);
  const parts = t.split(/^## /m).slice(1, 6).map((s) => { const [v, ...l] = s.split("\n"); return { v, l: l.filter((x) => x.trim()) }; });
  return <Modal title="What is new" wide foot={<Btn kind="main" onClick={shut}>Close</Btn>}><div className="helpdoc news">{parts.map((p) => <section key={p.v}><h3>Version {p.v}</h3><ul>{p.l.map((x, i) => <li key={i} className={/^\s+-/.test(x) ? "in" : ""}><span>{x.replace(/^\s*- /, "").split("**").map((w, n) => (n % 2 ? <b key={n}>{w}</b> : w))}</span></li>)}</ul></section>)}</div></Modal>;
}
export function Rights() {
  const [l, set] = useState<{ name: string; text: string }[]>([]), [on, setOn] = useState("own"); useEffect(() => { call("licences").then(set).catch(fail); }, []);
  return <Modal title="Rights and licences" wide foot={<Btn kind="main" onClick={shut}>Close</Btn>}><Tabs pills tabs={[["own", "KEO Studio"], ...l.map((x) => [x.name, x.name] as [string, string])]} value={on} onChange={setOn} />
    {on === "own" ? <div className="helpdoc rights"><h3>KEO Studio</h3><p>{RIGHTS} KEO Studio, its name, its logo and its design belong to {MAKER}.</p><h3>Your work is yours</h3><p>Everything you edit and export belongs to you. {MAKER} claims no rights in your projects, your media or your finished videos. They stay on your computer. Anything sent to an online AI you connected is shown to you first.</p><h3>Included in the app</h3><p>The built-in sounds, scenes, templates and effects may be used in your videos, also to earn money. Music, footage and fonts that you add yourself keep the rights of their owners.</p><h3>Work by others</h3><p>KEO Studio uses open-source programs, libraries and AI models. They belong to their makers and are used under their own licences, which are on the other tabs.</p></div>
      : <pre className="legal">{l.find((x) => x.name === on)?.text}</pre>}</Modal>;
}
