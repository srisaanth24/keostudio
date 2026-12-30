import { app, now, openSettings, poll, put } from "./hooks";
import { call } from "./api";

export const provider = () => { const a = app(); return a.providers.find((p) => p.id === a.settings.provider) ?? a.providers.find((p) => p.connected) ?? null; };
/** Explains what will be sent before the first request to each provider. */
export function withConsent(then: () => void, id?: string) { const p = id ? app().providers.find((x) => x.id === id) : provider(); if (!p?.connected) return openSettings("connections"); if (p.consent) return then(); put({ modal: { kind: "consent", provider: p.id, then } }); }
export function askAi(args: object, shown: string) {
  withConsent(async () => { const p = provider()!, chat = app().chat, earlier = chat.filter((m) => !m.error).slice(-6).map(({ role, text }) => ({ role, text })); put({ chat: [...chat, { role: "user", text: shown }], right: "ai", rightOpen: true }); try { const { answer, say } = await import("./guide"); await call("ai_ask", { provider: p.id, playhead: now(), frames: !!p.frames, earlier, help: answer(shown).slice(0, 4).map((t) => `${t.name}: ${say([t.what, ...(t.steps ?? [])].join(" "))}`), ...args }); poll(); } catch (e) { put({ chat: [...app().chat, { role: "assistant", text: String(e), error: true }] }); } });
}
