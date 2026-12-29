// Runs inside KEO Studio's own page and returns everything the guide book prints, straight from ui/src/book.ts.
const real = (n) => performance.getEntriesByType("resource").map((e) => e.name).find((x) => x.includes(n)) ?? n;
const Book = await import(real("/src/book.ts")), Guide = await import(real("/src/guide.ts")), Keys = await import(real("/src/shortcuts.ts")), Places = await import(real("/src/KeysModal.tsx"));
const names = {
  mac: { mod: "⌘", shift: "⇧", alt: "⌥", ctrl: "⌃", space: "Space", arrowleft: "←", arrowright: "→", arrowup: "↑", arrowdown: "↓", backspace: "Delete", delete: "Forward Delete", escape: "Esc", enter: "Return", home: "Home", end: "End", pageup: "Page Up", pagedown: "Page Down", tab: "Tab" },
  windows: { mod: "Ctrl", shift: "Shift", alt: "Alt", ctrl: "Win", space: "Space", arrowleft: "←", arrowright: "→", arrowup: "↑", arrowdown: "↓", backspace: "Backspace", delete: "Delete", escape: "Esc", enter: "Enter", home: "Home", end: "End", pageup: "Page Up", pagedown: "Page Down", tab: "Tab" },
};
const one = (k, on) => { const l = k.split("+"), a = k.endsWith("++") ? [...l.slice(0, -2), "+"] : k === "+" ? ["+"] : l; return a.map((x) => names[on][x] ?? x.toUpperCase()).join(on === "mac" ? "" : "+"); };
return JSON.stringify({
  chapters: Book.BOOK.map((c) => ({ id: c.id, title: c.title, about: c.about, topics: c.topics.map((t) => ({ name: t.name, what: t.what, steps: t.steps ?? [], where: Guide.where(t), next: (t.next ?? []) })) })),
  places: Places.PLACES,
  keys: Keys.SHORTCUTS.map((s) => ({ id: s.id, name: s.name, group: s.group, mac: s.keys.map((k) => one(k, "mac")), windows: s.keys.map((k) => one(k, "windows")) })),
});
