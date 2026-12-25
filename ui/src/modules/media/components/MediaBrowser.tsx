import { ArrowDownAZ, ArrowUpAZ, Folder, Grid3x3, LayoutGrid, List, Plus, Rows3, SlidersHorizontal, Upload } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { act, app, edit, put, setting, useApp, useProject } from "../../../store";
import { clock, type Media } from "../../../types";
import { Btn, cx, Empty, Icon, menu, Pic, Search, Select, Slider } from "../../../ui";
import { change, colour, dragPart, findMissing, importFiles, importMenu, many, newFolder, newTag, openSource, path, proxies, remove, subclipMenu, analyse, toTimeline, placed } from "../services";
import { aspectOf, go, listed, moving, mset, typeOf, TYPES, useMedia } from "../store";
import type { View } from "../types";
import { MediaItems } from "./MediaItems";
import { folderMenu, TOOLS } from "./MediaSidebar";

const VIEWS: [View, string, any][] = [["grid", "Thumbnails", LayoutGrid], ["list", "Details", List], ["film", "Filmstrip", Rows3], ["sheet", "Contact sheet", Grid3x3]];
const SORT: [string, string][] = [["name", "Name"], ["date", "Date added"], ["duration", "Length"], ["size", "File size"], ["resolution", "Resolution"], ["rating", "Rating"]];
export const titleOf = (p: any, page: string): string => page.startsWith("bin:") ? p.bins.find((b: any) => b.id === page.slice(4))?.name ?? "Folder" : page.startsWith("coll:") ? p.collections.find((c: any) => c.id === page.slice(5))?.name ?? "Collection" : page.startsWith("tag:") ? p.tags.find((t: any) => t.id === page.slice(4))?.name ?? "Tag" : ({ browse: "Browse", all: "All Media", favourites: "Favourites", recent: "Recent Imports", missing: "Missing Media", offline: "Offline Media", subclips: "Subclips", collections: "Collections", queue: "Import Queue", proxies: "Proxies", storage: "Storage & Locations" } as Record<string, string>)[page] ?? TYPES.find((t) => t[0] === page)?.[1] ?? TOOLS.find((t) => t[0] === page)?.[1] ?? "Media";

export function MediaBrowser() {
  const p = useProject()!, x = useMedia((s) => s.index), page = useMedia((s) => s.page), q = useMedia((s) => s.q), type = useMedia((s) => s.type), rate = useMedia((s) => s.fps), aspect = useMedia((s) => s.aspect), s = useApp((s) => s.settings), sel = useApp((s) => s.media), [more, setMore] = useState(false);
  const view: View = s.media_view ?? "grid", sort: string = s.media_sort ?? "name", down = !!s.media_down, coll = page.startsWith("coll:") ? p.collections.find((c) => c.id === page.slice(5)) : undefined, hand = !!coll && !coll.rules.length;
  const all = useMemo(() => listed(p, x, page), [p, x, page]);
  const rates = useMemo(() => [...new Set(all.filter((m) => m.kind === "video").map((m) => String(+m.fps.toFixed(2))))].sort((a, b) => +a - +b), [all]);
  const items = useMemo(() => {
    const w = q.toLowerCase().trim(), named = (m: Media) => !w || m.name.toLowerCase().includes(w) || m.notes.toLowerCase().includes(w) || m.tags.some((t) => p.tags.find((y) => y.id === t)?.name.toLowerCase().includes(w));
    // Searching from a folder looks inside its subfolders too.
    const pool = w && (page === "browse" || page.startsWith("bin:")) ? p.media.filter((m) => page === "browse" || within(p.bins, m.bin, page.slice(4))) : all;
    const l = pool.filter((m) => named(m) && (type === "all" || typeOf(m, x.items[m.id]) === type) && (rate === "all" || (m.kind === "video" && String(+m.fps.toFixed(2)) === rate)) && (aspect === "all" || aspectOf(m) === aspect));
    if ((hand && sort === "name") || (page === "recent" && sort === "name")) return l;
    const v = (m: Media): number | string => (sort === "date" ? m.imported : sort === "duration" ? m.duration : sort === "size" ? m.size : sort === "resolution" ? m.width * m.height : sort === "rating" ? m.rating : m.name);
    return [...l].sort((a, b) => { const x = v(a), y = v(b), c = typeof x === "string" ? x.localeCompare(y as string, undefined, { numeric: true }) : x - (y as number); return (down ? -c : c) || a.name.localeCompare(b.name); });
  }, [all, q, type, rate, aspect, sort, down, x, p, hand, page]);
  useEffect(() => { const f = () => put({ media: items.map((m) => m.id), focus: "media" }); addEventListener("keo-media-all", f); return () => removeEventListener("keo-media-all", f); }, [items]);
  // In a collection you fill, dropping one item on another puts it there.
  useEffect(() => {
    if (!hand || !coll) return;
    const f = (e: Event) => { const { item, x, y } = (e as CustomEvent).detail, to = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-media]")?.dataset.media; if (item.kind !== "media" || !to) return; const ids: string[] = item.items.map((i: any) => i.media); if (ids.includes(to)) return; const rest = coll.items.filter((i) => !ids.includes(i)), at = rest.indexOf(to), after = coll.items.indexOf(ids[0]) < coll.items.indexOf(to) ? 1 : 0; edit([{ operation: "update_collection", collection_id: coll.id, items: [...rest.slice(0, at + after), ...ids, ...rest.slice(at + after)] }], "Reorder collection"); };
    addEventListener("keo-drop", f); return () => removeEventListener("keo-drop", f);
  }, [hand, coll]);
  const folder = page === "browse" ? null : page.startsWith("bin:") ? page.slice(4) : undefined, folders = folder === undefined || q ? [] : p.bins.filter((b) => (p.bins.some((x) => x.id === b.parent) ? b.parent : null) === folder), filtered = type !== "all" || rate !== "all" || aspect !== "all", gone = page === "missing" || page === "offline", picked = sel.filter((i) => p.media.some((m) => m.id === i));
  return <>
    <div className="mbar"><Search value={q} onChange={(v) => mset({ q: v })} placeholder={`Search ${titleOf(p, page).toLowerCase()}`} /><Icon label="Filters" on={more || filtered} onClick={() => setMore(!more)}><SlidersHorizontal size={13} /></Icon></div>
    {(more || filtered) && <div className="mfilters"><Select label="Type" value={type} options={[["all", "Any type"], ...TYPES]} onChange={(v) => mset({ type: v })} /><Select label="Frame rate" value={rate} options={[["all", "Any rate"], ...rates.map((r) => [r, `${r} fps`] as [string, string])]} onChange={(v) => mset({ fps: v })} /><Select label="Shape" value={aspect} options={[["all", "Any shape"], ["landscape", "Landscape"], ["portrait", "Portrait"], ["square", "Square"], ["ultrawide", "Ultrawide"]]} onChange={(v) => mset({ aspect: v })} />{filtered && <button className="link" onClick={() => mset({ type: "all", fps: "all", aspect: "all" })}>Clear</button>}</div>}
    <div className="mtools">{VIEWS.map(([k, l, I]) => <Icon key={k} label={l} on={view === k} onClick={() => setting("media_view", k)}><I size={13} /></Icon>)}<Select label="Sort by" value={sort} options={hand ? [["name", "Your order"], ...SORT.slice(1)] : SORT} onChange={(v) => setting("media_sort", v)} /><Icon label={down ? "Descending order" : "Ascending order"} onClick={() => setting("media_down", !down)}>{down ? <ArrowUpAZ size={13} /> : <ArrowDownAZ size={13} />}</Icon>{(view === "grid" || view === "sheet") && <div className="vol"><Slider label="Thumbnail size" value={s.media_size ?? 116} min={64} max={260} home={116} num={false} onChange={(v, d) => { put({ settings: { ...app().settings, media_size: v } }); if (d) setting("media_size", v); }} /></div>}</div>
    {picked.length > 1 && <div className="mpicked"><b>{picked.length} selected</b><button className="link" onClick={() => toTimeline(picked.map((i) => placed(p.media.find((m) => m.id === i)!)))}>Add to timeline</button><button className="link" onClick={() => newTag(picked)}>Tag</button><button className="link" onClick={() => change(picked, { favorite: true }, "Favourite")}>Favourite</button><button className="link" onClick={() => proxies(picked)}>Proxies</button><button className="link" onClick={() => analyse(picked)}>Analyse</button><button className="link" onClick={() => remove(picked)}>Remove</button></div>}
    {gone && items.length > 0 && <div className="warn"><span>{page === "offline" ? "These are on drives that are not connected. They come back by themselves when you connect the drive." : "These files were moved, renamed or deleted. Your edits are kept."}</span><Btn kind="main" onClick={() => findMissing(false)}>Find them</Btn><Btn onClick={() => findMissing(true)}>Search a folder…</Btn><Btn kind="quiet" onClick={() => act("media_check")}>Check again</Btn></div>}
    {coll?.description && <p className="mute pad">{coll.description}</p>}
    <div className="mscroll" onPointerDown={(e) => { if (e.target === e.currentTarget && !e.button) put({ media: [] }); }} onContextMenu={(e) => { if (!(e.target as HTMLElement).closest("[data-media],[data-bin]")) menu(e, [{ label: "Import files…", run: () => importFiles() }, { label: "New folder…", run: () => newFolder(folder ?? null) }, null, { label: "Select all", run: () => put({ media: items.map((m) => m.id), focus: "media" }) }]); }}>
      {folder && <button className="crumb" data-bin={p.bins.find((b) => b.id === folder)?.parent ?? ""} onClick={() => { const b = p.bins.find((b) => b.id === folder)?.parent; go(b ? "bin:" + b : "browse"); }}>‹ {path(p.bins, folder)}</button>}
      {folders.length > 0 && <div className="mfolders">{folders.map((b) => <button key={b.id} data-bin={b.id} onDoubleClick={() => go("bin:" + b.id)} onClick={() => go("bin:" + b.id)} onContextMenu={(e) => folderMenu(e, b)}><Folder size={15} fill="currentColor" /><span>{b.name}</span><small>{p.media.filter((m) => within(p.bins, m.bin, b.id)).length}</small></button>)}</div>}
      {!p.media.length ? <button className="dropzone-big" onClick={importMenu}><Upload size={24} /><b>Import video, audio and images</b><span>Click here or drop files and folders anywhere in the window. Your originals are never changed.</span></button> : items.length ? <MediaItems items={items} view={view} size={s.media_size ?? 116} dense={(s.media_size ?? 116) < 90} /> : folders.length ? null : <Nothing page={page} q={!!q || filtered} hand={hand} />}
    </div></>;
}
const within = (bins: { id: string; parent: string | null }[], bin: string | null, root: string): boolean => bin === root || (!!bin && within(bins, bins.find((b) => b.id === bin)?.parent ?? null, root));
function Nothing({ page, q, hand }: { page: string; q: boolean; hand: boolean }) {
  if (q) return <Empty title="Nothing found">Try another word or fewer filters. To search by what is in the picture, use <button className="link" onClick={() => go("search")}>Semantic Search</button>.</Empty>;
  if (hand) return <Empty title="Empty collection">Drag media here from any list, or right-click it and choose Add to collection.</Empty>;
  if (page === "missing" || page === "offline") return <Empty title="Everything is here">All files this project uses can be found.</Empty>;
  if (page === "favourites") return <Empty title="No favourites yet">Right-click media and choose Add to favourites.</Empty>;
  return <Empty title="Nothing here yet"><Btn onClick={() => importFiles()}><Plus size={13} />Import files</Btn></Empty>;
}
export function Subclips() {
  const p = useProject()!; if (!p.subclips.length) return <Empty title="No subclips">Set In and Out in the player and save the part as a subclip, or save detected scenes.</Empty>;
  return <div className="mscroll"><div className="mgrid" style={{ ["--tile" as any]: "130px" }}>{p.subclips.map((s) => { const m = p.media.find((m) => m.id === s.media_id); return m && <div key={s.id} className={cx("tile media", m.offline && "gone")} onContextMenu={(e) => subclipMenu(e, s)}><button className="hit" aria-label={s.name} onPointerDown={(e) => !m.offline && dragPart(e, m, [s.start, s.end], s.name)} onClick={() => openSource(m.id, s.start)} onDoubleClick={() => toTimeline([{ media: m.id, subclip: s.id }])}><Pic cmd="thumb" args={{ media: m.id, seconds: s.start + (s.end - s.start) / 2 }} version={m.path} /><time>{clock(s.end - s.start)}</time></button><span title={m.name}>{s.name}<small>{m.name} · {clock(s.start)}</small></span></div>; })}</div></div>;
}
export function Collections() {
  const p = useProject()!, x = useMedia((s) => s.index);
  return <div className="mscroll"><div className="chips pad"><Btn onClick={() => put({ modal: { kind: "collection", smart: false } })}><Plus size={13} />Collection</Btn><Btn onClick={() => put({ modal: { kind: "collection", smart: true } })}><Plus size={13} />Smart collection</Btn></div>
    {!p.collections.length && <Empty title="No collections yet">A collection gathers media from any folder without copying files. A smart collection fills itself from rules.</Empty>}
    <div className="rows">{p.collections.map((c) => { const ids = x.collections[c.id] ?? [], m = p.media.filter((m) => ids.includes(m.id) && m.width).slice(0, 3); return <div key={c.id}><i className="ctint" style={{ background: colour(c.color) }} /><span><button className="cname" onClick={() => go("coll:" + c.id)}>{c.name}</button><small>{c.rules.length ? "Smart · " : ""}{many(ids.length)}{c.description && ` · ${c.description}`}</small></span><span className="trio">{m.map((m) => <Pic key={m.id} cmd="thumb" args={{ media: m.id, seconds: moving(m) ? Math.min(1, m.duration / 3) : 0 }} version={m.path} />)}</span><Btn kind="quiet" onClick={() => put({ modal: { kind: "collection", id: c.id } })}>Edit</Btn></div>; })}</div></div>;
}
