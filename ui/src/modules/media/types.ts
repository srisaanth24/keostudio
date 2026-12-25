import type { Media } from "../../types";
export type ProxyState = { state: "not_needed" | "none" | "queued" | "generating" | "ready" | "failed" | "offline"; progress?: number; error?: string; path?: string; on?: boolean };
/** The short version of what local analysis found in a file. */
export type About = { labels: [string, number][]; seen: Record<string, number>; classes: [string, number][]; quality: number | null; advice: string[]; shots: number; speech: number; music: number; silence: number; clips: number; transcript: boolean; done: string[] };
export type Entry = { proxy: ProxyState; drive: string | null; used: boolean; about: About | null; alpha: boolean };
export type Index = { rev: number; items: Record<string, Entry>; collections: Record<string, string[]> };
export type Stage = "waiting" | "importing" | "metadata" | "thumbnail" | "waveform" | "proxy" | "analysis" | "completed" | "failed" | "cancelled";
export type QueueItem = { id: string; name: string; path: string; state: Stage; progress: number; note: string; error: string; media: string | null; active: boolean };
export type ImportOptions = { copy: boolean; folder: string | null; structure: boolean; thumbnails: boolean; waveforms: boolean; metadata: boolean; proxies: boolean; analysis: boolean; duplicates: boolean; sequences: boolean; sequence_fps: number; sound_only?: boolean; whole_set?: boolean };
export type Scene = { start: number; end: number; classes: [string, number][]; labels: string[]; people: number; faces: number; motion: number; shake: number };
export type Report = { about: About | null; scenes: Scene[]; objects: { name: string; group: string; count: number; confidence: number; times: number[] }[]; audio: null | { speech: [number, number][]; music: [number, number][]; noise: [number, number][]; silence: [number, number][]; peak_db: number; level_db: number; floor_db: number; clipped: number[]; clips: number }; quality: null | { scores: Record<string, number>; overall: number; advice: string[] }; transcript: [number, number, string][]; partial: boolean; facts: { kind: string; model: string; created_at: number; current: boolean }[] };
export type Found = { media: string; start: number; end: number; at: number; score: number; why: string[]; lacks: string[] };
export type Group = { kind: "exact" | "image" | "similar" | "frames"; score: number; keep: string; media: { id: string; used: boolean }[] };
export type View = "grid" | "list" | "film" | "sheet";
/** Where the module is: a library list, `bin:`, `coll:` or `tag:` with an id, or one of the tools. */
export type Page = string;
export type Item = Media & { e?: Entry };
