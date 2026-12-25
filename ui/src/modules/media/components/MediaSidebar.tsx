import { AudioLines, ChevronDown, ChevronRight, Clapperboard, Copy, FileAudio, FileImage, FileVideo, Film, Folder, FolderOpen, FolderPlus, Gauge, HardDrive, Images, Import, Layers, Library, ListVideo, Plus, ScanSearch, Search as Find, Shapes, Sparkles, Star, Tag as TagIcon, TriangleAlert, Unplug, Clock3, Users } from "lucide-react";
import { useEffect } from "react";
import { app, edit, put, toast, useApp, useProject } from "../../../store";
import type { Bin } from "../../../types";
import { cx, Icon, menu } from "../../../ui";
import { addToCollection, colour, moveTo, newCollection, newFolder, newTag, tag } from "../services";
import { go, listed, mset, TYPES, useMedia } from "../store";

const ICONS: Record<string, any> = { videos: FileVideo, images: FileImage, audio: FileAudio, graphics: Shapes, sequences: Images };
export const TOOLS: [string, string, any][] = [["search", "Semantic Search", Find], ["scenes", "Scene Detection", Clapperboard], ["objects", "Object Detection", Users], ["speech", "Speech & Transcript", AudioLines], ["classes", "Footage Types", ScanSearch], ["quality", "Quality Analysis", Gauge], ["duplicates", "Duplicate Detection", Copy]];

function Link({ page, icon: I, label, n, warn, tint, onMenu, drop, depth = 0, twist }: { page: string; icon: any; label: string; n?: number; warn?: boolean; tint?: string; onMenu?: (e: React.MouseEvent) => void; drop?: Record<string, string>; depth?: number; twist?: React.ReactNode }) {
  const on = useMedia((s) => s.page === page);
  return <div className={cx("mlink", on && "on", warn && !!n && "alert")} style={{ paddingLeft: 6 + depth * 12 }} {...drop} onContextMenu={onMenu}>{twist}<button aria-current={on} onClick={() => go(page)} title={label}><I size={13} color={tint} fill={tint && I === Folder ? tint : "none"} /><span>{label}</span>{n !== undefined && n > 0 && <small>{n}</small>}</button></div>;
}
function Head({ id, label, children }: { id: string; label: string; children?: React.ReactNode }) {
  const shut = useMedia((s) => s.open["-" + id]);
  return <header className="mhead"><button aria-expanded={!shut} onClick={() => mset({ open: { ...useMedia.getState().open, ["-" + id]: !shut } })}>{shut ? <ChevronRight size={11} /> : <ChevronDown size={11} />}{label}</button>{children}</header>;
}
const shutOf = (o: Record<string, boolean>, id: string) => !!o["-" + id];
export function folderMenu(e: React.MouseEvent, b: Bin) {
  const p = app().st!.project, inside = (id: string): boolean => id === b.id || p.bins.some((x) => x.id === id && !!x.parent && inside(x.parent));
  menu(e, [{ label: "Open", run: () => go("bin:" + b.id) }, { label: "New folder inside…", run: () => newFolder(b.id) }, { label: "Rename…", run: () => put({ modal: { kind: "rename", title: "Rename folder", value: b.name, done: (v: string) => edit([{ operation: "update_bin", bin_id: b.id, name: v }], "Rename folder") } }) },
    { label: "Move to ▸", run: () => menu(e, [{ label: "Top level", on: !b.parent, run: () => edit([{ operation: "update_bin", bin_id: b.id, parent: null }], "Move folder") }, ...p.bins.filter((x) => !inside(x.id)).map((x) => ({ label: x.name, on: b.parent === x.id, run: () => edit([{ operation: "update_bin", bin_id: b.id, parent: x.id }], "Move folder") }))]) },
    null, { label: "Delete folder", run: () => { if (useMedia.getState().page === "bin:" + b.id) go("browse"); edit([{ operation: "remove_bin", bin_id: b.id }], "Delete folder").then((v) => v && toast("Folder deleted. Its media moved up one level.")); } }]);
}
export function MediaSidebar() {
  const p = useProject()!, x = useMedia((s) => s.index), open = useMedia((s) => s.open), q = useMedia((s) => s.q).toLowerCase(), page = useMedia((s) => s.page), imports = useApp((s) => s.status?.imports);
  const n = (k: string) => listed(p, x, k).length, twist = (id: string) => mset({ open: { ...open, [id]: !open[id] } });
  // Media dragged onto a folder, collection or tag.
  useEffect(() => {
    const f = (e: Event) => {
      const { item, x, y } = (e as CustomEvent).detail; if (item.kind !== "media") return;
      const el = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-bin],[data-coll],[data-tag]"), ids: string[] = [...new Set<string>((item.items ?? [{ media: item.id }]).map((i: any) => i.media))];
      if (!el) return;
      if (el.dataset.bin !== undefined) moveTo(ids, el.dataset.bin || null); else if (el.dataset.coll) addToCollection(el.dataset.coll, ids); else if (el.dataset.tag) tag(ids, [p.tags.find((t) => t.id === el.dataset.tag)!.name]);
    };
    addEventListener("keo-drop", f); return () => removeEventListener("keo-drop", f);
  });
  const tree = (parent: string | null, depth: number): React.ReactNode => p.bins.filter((b) => (b.parent && p.bins.some((x) => x.id === b.parent) ? b.parent : null) === parent).sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true })).map((b) => {
    const kids = p.bins.some((x) => x.parent === b.id), on = !!open[b.id];
    return <div key={b.id}><Link page={"bin:" + b.id} icon={page === "bin:" + b.id ? FolderOpen : Folder} label={b.name} n={p.media.filter((m) => m.bin === b.id).length} depth={depth} drop={{ "data-bin": b.id }} onMenu={(e) => folderMenu(e, b)} twist={<button className={cx("twist", !kids && "off")} aria-label={on ? `Close ${b.name}` : `Open ${b.name}`} aria-expanded={on} tabIndex={kids ? 0 : -1} onClick={() => kids && twist(b.id)}>{on ? <ChevronDown size={11} /> : <ChevronRight size={11} />}</button>} />{on && tree(b.id, depth + 1)}</div>;
  });
  const found = q ? p.bins.filter((b) => b.name.toLowerCase().includes(q)) : [];
  const smart = p.collections.filter((c) => c.rules.length), own = p.collections.filter((c) => !c.rules.length);
  const coll = (c: (typeof p.collections)[number]) => <Link key={c.id} page={"coll:" + c.id} icon={c.rules.length ? Sparkles : Layers} label={c.name} tint={colour(c.color) === "transparent" ? undefined : colour(c.color)} n={(x.collections[c.id] ?? []).length} drop={c.rules.length ? undefined : { "data-coll": c.id }} onMenu={(e) => menu(e, [{ label: "Open", run: () => go("coll:" + c.id) }, { label: "Edit…", run: () => put({ modal: { kind: "collection", id: c.id } }) }, null, { label: "Delete collection", run: () => { if (page === "coll:" + c.id) go("all"); edit([{ operation: "remove_collection", collection_id: c.id }], "Delete collection"); } }])} />;
  return <nav className="mside" aria-label="Media sections">
    <Head id="lib" label="Library" />
    {!shutOf(open, "lib") && <><Link page="all" icon={Library} label="All Media" n={p.media.length} />{TYPES.map(([k, l]) => <Link key={k} page={k} icon={ICONS[k]} label={l} n={n(k)} />)}<Link page="favourites" icon={Star} label="Favourites" n={n("favourites")} /><Link page="recent" icon={Clock3} label="Recent Imports" n={n("recent")} />{p.subclips.length > 0 && <Link page="subclips" icon={ListVideo} label="Subclips" n={p.subclips.length} />}<Link page="missing" icon={TriangleAlert} label="Missing Media" n={n("missing")} warn /><Link page="offline" icon={Unplug} label="Offline Media" n={n("offline")} warn /></>}
    <Head id="fold" label="Folders"><Icon label="New folder" onClick={() => newFolder(page.startsWith("bin:") ? page.slice(4) : null)}><FolderPlus size={12} /></Icon></Head>
    {!shutOf(open, "fold") && <><Link page="browse" icon={Film} label="Browse" drop={{ "data-bin": "" }} />{q ? found.map((b) => <Link key={b.id} page={"bin:" + b.id} icon={Folder} label={b.name} depth={1} drop={{ "data-bin": b.id }} onMenu={(e) => folderMenu(e, b)} />) : tree(null, 1)}</>}
    <Head id="coll" label="Collections"><Icon label="New collection" onClick={(e) => menu(e, [{ label: "Collection you fill…", run: () => newCollection(false) }, { label: "Smart collection…", run: () => newCollection(true) }])}><Plus size={12} /></Icon></Head>
    {!shutOf(open, "coll") && <><Link page="collections" icon={Layers} label="All Collections" n={p.collections.length} />{smart.map(coll)}{own.map(coll)}</>}
    {(p.tags.length > 0 || page.startsWith("tag:")) && <><Head id="tags" label="Tags"><Icon label="New tag" onClick={() => newTag([])}><Plus size={12} /></Icon></Head>{!shutOf(open, "tags") && p.tags.map((t) => <Link key={t.id} page={"tag:" + t.id} icon={TagIcon} label={t.name} tint={colour(t.color) === "transparent" ? undefined : colour(t.color)} n={p.media.filter((m) => m.tags.includes(t.id)).length} drop={{ "data-tag": t.id }} onMenu={(e) => menu(e, [{ label: "Rename…", run: () => put({ modal: { kind: "rename", title: "Rename tag", value: t.name, done: (v: string) => edit([{ operation: "update_tag", tag_id: t.id, name: v }], "Rename tag") } }) }, { label: "Colour ▸", run: () => menu(e, ["red", "orange", "yellow", "green", "teal", "blue", "purple", "pink"].map((c) => ({ label: c[0].toUpperCase() + c.slice(1), on: t.color === c, run: () => edit([{ operation: "update_tag", tag_id: t.id, color: c }], "Tag colour") }))) }, null, { label: "Delete tag", run: () => { if (page === "tag:" + t.id) go("all"); edit([{ operation: "remove_tag", tag_id: t.id }], "Delete tag"); } }])} />)}</>}
    <Head id="ai" label="AI Analysis" />
    {!shutOf(open, "ai") && TOOLS.map(([k, l, I]) => <Link key={k} page={k} icon={I} label={l} />)}
    <Head id="man" label="Manage" />
    {!shutOf(open, "man") && <><Link page="queue" icon={Import} label="Import Queue" n={imports?.total} warn={!!imports?.failed} /><Link page="proxies" icon={Gauge} label="Proxies" /><Link page="storage" icon={HardDrive} label="Storage & Locations" /></>}
  </nav>;
}
