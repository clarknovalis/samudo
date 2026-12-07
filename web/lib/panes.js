// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The bar and its pane (ADR 0159): which entry of the bar is open, what
// kind of pane it has, what is picked in the pane, and what this browser
// keeps of it. The first half is plain functions, tested by
// web/tests/panes.mjs; the second holds this browser's copy.

// The entry of the bar that only opens a pane (§1): the perspectives.
export const PERSPECTIVES = "view:perspectives";

export const KINDS = ["none", "projects", "tags", "days", "calendar", "review", "perspectives"];

// The kind of pane of a fixed view (§2).
const VIEW_PANES = {
  inbox: "none",
  time: "none",
  everything: "projects",
  project: "projects",
  tags: "tags",
  stuck: "projects",
  today: "tags",
  flagged: "tags",
  forecast: "days",
  calendar: "calendar",
  review: "review",
  perspectives: "perspectives",
};

// The entry of the bar that stands for the open view. `view` is the
// state's view (a search keeps it), `chosen` the entry picked in the bar
// when it only opens a pane, `order` the keys the bar shows. A project
// belongs to "Projects"; a perspective that is not in the bar to
// "Perspectives".
export function entryOf(view, chosen, order) {
  if (chosen === PERSPECTIVES && order.includes(PERSPECTIVES)) return PERSPECTIVES;
  if (!view) return null;
  if (view.kind === "project") return "view:everything";
  if (view.kind === "perspective") {
    const key = `perspective:${view.perspective}`;
    if (order.includes(key)) return key;
    return order.includes(PERSPECTIVES) ? PERSPECTIVES : null;
  }
  return `view:${view.kind}`;
}

// The kind of pane of an entry; `perspective` is the perspective an
// entry `perspective:<id>` names. A perspective grouped by project or
// folder lists projects, every other one tags, a block perspective too.
export function paneKind(key, perspective = null) {
  if (typeof key !== "string") return "none";
  if (key.startsWith("view:")) return VIEW_PANES[key.slice(5)] ?? "none";
  if (key.startsWith("perspective:")) {
    if (!perspective) return "none";
    if (perspective.blocks?.length) return "tags";
    const group = perspective.arrange?.group ?? "project";
    return group === "project" || group === "folder" ? "projects" : "tags";
  }
  return "none";
}

// --- The pick (§3) -----------------------------------------------------

export const NO_PICK = { entry: null, ids: [] };

// A click on `id` in the pane of `entry`: alone it picks that one, or
// clears it when it was the only one; with the modifier it adds or takes
// away. A pick of another entry is gone.
export function pickOf(pick, entry, id, many = false) {
  const ids = pick.entry === entry ? pick.ids : [];
  if (many) return { entry, ids: ids.includes(id) ? ids.filter((x) => x !== id) : [...ids, id] };
  return { entry, ids: ids.length === 1 && ids[0] === id ? [] : [id] };
}

// What is picked for `entry`, nothing when the pick belongs to another.
export const pickedIn = (pick, entry) => (pick.entry === entry ? pick.ids : []);

// --- What this browser keeps (§8) --------------------------------------

export const STATUSES = ["remaining", "active", "on_hold", "completed", "dropped", "all"];

const DEFAULTS = { folded: [], titles: true, status: "remaining", calendarsOff: [] };

const strings = (list) => (Array.isArray(list) ? [...new Set(list.filter((x) => typeof x === "string"))] : []);

// The JSON this browser kept, made to count; anything unknown is dropped.
export function keptOf(text) {
  let raw = null;
  try {
    raw = typeof text === "string" ? JSON.parse(text) : null;
  } catch {
    raw = null;
  }
  if (!raw || typeof raw !== "object") return { ...DEFAULTS };
  return {
    folded: strings(raw.folded),
    titles: raw.titles !== false,
    status: STATUSES.includes(raw.status) ? raw.status : DEFAULTS.status,
    calendarsOff: strings(raw.calendarsOff),
  };
}

// The pane of `key` folded or unfolded: a second click on the open entry.
export function withFolded(kept, key, on) {
  const folded = kept.folded.filter((k) => k !== key);
  if (on) folded.push(key);
  return { ...kept, folded };
}

export const isFolded = (kept, key) => kept.folded.includes(key);

// Whether a project counts under a status of the filter (§2).
export function projectIn(status, project) {
  const s = project.status ?? "active";
  switch (status) {
    case "remaining":
      return s === "active" || s === "on_hold";
    case "all":
      return true;
    default:
      return s === status;
  }
}

// --- This browser ------------------------------------------------------

const KEY = "samu.panes";
let kept;

function load() {
  if (kept !== undefined) return kept;
  try {
    kept = keptOf(localStorage.getItem(KEY));
  } catch {
    kept = keptOf(null);
  }
  return kept;
}

export const paneKept = () => load();

// Whether a calendar's appointments are drawn: not when switched off in
// the calendar pane (§2).
export const calendarShown = (id) => !load().calendarsOff.includes(id);

export function keepPane(next) {
  kept = next;
  try {
    localStorage.setItem(KEY, JSON.stringify(kept));
  } catch {
    // Private mode: kept as long as the page.
  }
}
