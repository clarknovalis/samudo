// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// Window layouts (ADR 0151): the sidebar's step and whether the inspector
// is open, kept in this browser per kind of view. The first half is plain
// functions on what was kept, tested by web/tests/windows.mjs; the second
// holds this browser's copy.

// The kinds a layout is kept for (§5): not one per view.
export const KINDS = ["list", "board", "matrix", "calendar", "report"];
export const SIDES = ["full", "narrow", "hidden"];

// The four layouts of the menu (§3): whether the sidebar and the inspector
// are there.
export const PRESETS = [
  { id: "all", side: true, detail: true },
  { id: "no-detail", side: true, detail: false },
  { id: "no-side", side: false, detail: true },
  { id: "middle", side: false, detail: false },
];

// The kind of what is on screen: `view` is the shown view, `drawnAs` how
// the middle draws it ("list", "table", "board" or "matrix").
export function kindOf(view, drawnAs) {
  if (view?.kind === "calendar") return "calendar";
  if (view?.kind === "time") return "report";
  if (drawnAs === "board" || drawnAs === "matrix") return drawnAs;
  return "list";
}

// What the browser kept, made to count: an object of known kinds with a
// known step and "open" or "closed". Anything else is dropped.
export function keptOf(text) {
  let raw = null;
  try {
    raw = typeof text === "string" ? JSON.parse(text) : null;
  } catch {
    raw = null;
  }
  const kept = {};
  if (!raw || typeof raw !== "object") return kept;
  for (const kind of KINDS) {
    const entry = raw[kind];
    if (!entry || typeof entry !== "object") continue;
    const side = SIDES.includes(entry.side) ? entry.side : null;
    const detail = entry.detail === "open" || entry.detail === "closed" ? entry.detail : null;
    if (side || detail) kept[kind] = { ...(side ? { side } : {}), ...(detail ? { detail } : {}) };
  }
  return kept;
}

// The layout of a kind: its own choice, else the sidebar's step from
// before (ADR 0055) and an open inspector.
export function layoutOf(kept, kind, fallbackSide) {
  const entry = kept[kind] ?? {};
  return {
    side: entry.side ?? (SIDES.includes(fallbackSide) ? fallbackSide : "full"),
    detail: entry.detail ?? "open",
  };
}

const withLayout = (kept, kind, layout) => ({ ...kept, [kind]: layout });

export const withSide = (kept, kind, fallbackSide, side) =>
  SIDES.includes(side) ? withLayout(kept, kind, { ...layoutOf(kept, kind, fallbackSide), side }) : kept;

export const withDetail = (kept, kind, fallbackSide, detail) =>
  withLayout(kept, kind, { ...layoutOf(kept, kind, fallbackSide), detail: detail === "closed" ? "closed" : "open" });

// The menu only says whether the sidebar is there: a narrow one stays
// narrow, a hidden one comes back full.
export function withPreset(kept, kind, fallbackSide, id) {
  const preset = PRESETS.find((p) => p.id === id);
  if (!preset) return kept;
  const now = layoutOf(kept, kind, fallbackSide);
  const side = preset.side ? (now.side === "hidden" ? "full" : now.side) : "hidden";
  return withLayout(kept, kind, { side, detail: preset.detail ? "open" : "closed" });
}

// Which of the four a layout is.
export const presetOf = (layout) =>
  PRESETS.find((p) => p.side === (layout.side !== "hidden") && p.detail === (layout.detail === "open")).id;

// --- This browser ------------------------------------------------------

const KEY = "samu.windows";
// The sidebar's step before the layouts; read as the fallback, no longer
// written.
const OLD_SIDE_KEY = "samu.sidebar";

let kept;
let oldSide;
let kind = "list";

function load() {
  if (kept !== undefined) return;
  try {
    kept = keptOf(localStorage.getItem(KEY));
    oldSide = localStorage.getItem(OLD_SIDE_KEY);
  } catch {
    kept = {};
    oldSide = null;
  }
}

function save(next) {
  kept = next;
  try {
    localStorage.setItem(KEY, JSON.stringify(kept));
  } catch {
    // Private mode: the layouts last as long as the page.
  }
}

// The kind on screen, told before each draw.
export function setKind(next) {
  kind = KINDS.includes(next) ? next : "list";
}

export function layout() {
  load();
  return layoutOf(kept, kind, oldSide);
}

export function setSide(side) {
  load();
  save(withSide(kept, kind, oldSide, side));
}

export function setDetail(detail) {
  load();
  save(withDetail(kept, kind, oldSide, detail));
}

export function choosePreset(id) {
  load();
  save(withPreset(kept, kind, oldSide, id));
}

// Up to 800 px the list and the task take turns (ADR 0055 §5): the
// inspector cannot be closed there.
const small = () => Boolean(globalThis.matchMedia?.("(max-width: 800px)").matches);

export const detailClosed = () => !small() && layout().detail === "closed";
