import { PanelLeft, Plus } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useProject } from "../../store";
import { Btn, cx, Icon } from "../../ui";
import { Classes, Objects, QualityPage, Scenes, SemanticSearch, Speech } from "./components/AIAnalysisPanel";
import { Duplicates } from "./components/Duplicates";
import { ImportQueue } from "./components/ImportQueue";
import { Collections, MediaBrowser, Subclips, titleOf } from "./components/MediaBrowser";
import { MediaSidebar } from "./components/MediaSidebar";
import { ProxyManager } from "./components/ProxyManager";
import { Storage } from "./components/Storage";
import { importFiles, importMenu } from "./services";
import { useMedia, useSelected } from "./store";
import "./media.css";

let wasOpen = true;
export function MediaPanel() {
  const page = useMedia((s) => s.page), p = useProject()!, m = useSelected()[0], [side, setSide] = useState(wasOpen), box = useRef<HTMLDivElement>(null), [thin, setThin] = useState(false), [peek, setPeek] = useState(false), list = thin ? peek : side;
  // In a narrow section the list of folders and the files take turns, so neither is cut off.
  useEffect(() => { const o = new ResizeObserver(([e]) => setThin(e.contentRect.width < 320)); o.observe(box.current!); return () => o.disconnect(); }, []);
  useEffect(() => setPeek(false), [page, thin]);
  const tool = { search: <SemanticSearch />, scenes: <Scenes m={m} />, objects: <Objects m={m} />, speech: <Speech m={m} />, classes: <Classes m={m} />, quality: <QualityPage m={m} />, duplicates: <Duplicates />, queue: <ImportQueue />, proxies: <ProxyManager />, storage: <Storage />, subclips: <Subclips />, collections: <Collections /> }[page];
  return <div ref={box} className={cx("mroot", list && "side", thin && "thin")}>{list && !thin && <MediaSidebar />}<div className="mmain"><header className="ph"><Icon label={list ? "Hide sections" : "Show sections"} on={list} onClick={() => { if (thin) return setPeek(!peek); wasOpen = !side; setSide(!side); }}><PanelLeft size={14} /></Icon><h2>{titleOf(p, page)}</h2><span className="split"><Btn kind="main" onClick={() => importFiles()}><Plus size={13} />Import</Btn><Btn kind="main" aria-label="More ways to import" onClick={importMenu}>▾</Btn></span></header>{thin && peek ? <MediaSidebar /> : tool ?? <MediaBrowser />}</div></div>;
}
