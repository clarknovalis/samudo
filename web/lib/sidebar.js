// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// Left: the built-in views and the tree of folders and projects, each with
// a count of what is available there (ADR 0020 §1). The counts add up what
// the server computed; they decide nothing. In the tree one makes, renames,
// moves and folds projects and folders (ADR 0041).

import { api, change } from "./api.js";
import { draggedTasks, dropFlag, dropPlanned, dropTag, dropTasks, forgetDrag } from "./bulk.js";
import { $, el, icon, replace } from "./dom.js";
import { openPlacePalette } from "./palette.js";
import { byPosition, createPlace, movePlace, placeOf, renamePlace, subtree } from "./placeops.js";
import {
  createPerspective,
  deletePerspective,
  duplicate,
  holds,
  movePerspective,
  perspectiveOf,
  perspectiveShows,
  perspectives,
  renamePerspective,
  searchOf,
  setIcon,
} from "./perspectives.js";
import { assemble, isBlocks, union } from "./blocks.js";
import { isBlockOfAnother, openBlocks } from "./blockdialog.js";
import { openSettings } from "./settings.js";
import { matcher } from "./query.js";
import { byId, chooseFocus, isOpen, onlyIn, searching, shown, state, toggleFold, update } from "./state.js";
import { focusPath } from "./jump.js";
import { filterKeeps } from "./list.js";
import { addDays, dayOf, shortDay, today } from "./words.js";
import { canHandOver, handOver } from "./handover.js";
import { locale, tr } from "./i18n.js";
import { tinted } from "./appointment.js";
import { calendarChoice, setCalendarChoice } from "./calendar.js";
import { SIDES, layout, setSide } from "./windows.js";
import {
  NO_PICK,
  PERSPECTIVES,
  entryOf,
  isFolded,
  keepPane,
  paneKept,
  paneKind,
  pickOf,
  pickedIn,
  projectIn,
  withFolded,
} from "./panes.js";
import {
  ENTRIES,
  INBOX,
  VIEWS,
  loadArrangement,
  moveBefore,
  parseKey,
  perspectiveKey,
  saveArrangement,
  setHidden,
  toPerspectives,
  viewKey,
} from "./arrange.js";

// The fixed views and the arranged upper list live in arrange.js (ADR 0142).
export { VIEWS };

// The arrangement as drawn last; the menus and drops act on it.
let arranged = loadArrangement([]);
const arrange = (next) => {
  saveArrangement(next);
  update({});
};
export const hideInSidebar = (key) => arrange(setHidden(arranged, key, true));

// --- The bar and its pane (ADR 0159) -------------------------------------

// The open entry of the bar and the kind of its pane, as drawn last; the
// list reads the pick through it. `shown`: the pane's column is there.
let pane = { entry: null, kind: "none", shown: false };
// "Perspectives" picked in the bar (§1), for the view it was picked at:
// another view, opened from anywhere but its pane, ends it.
let chosenEntry = null;
let chosenFor = null;
// What is picked in the pane (§3); never kept.
let pick = NO_PICK;
// Up to 800 px the pane is a page of its own over the list (§7), open
// after a tap on the open entry until a pick, another entry or Escape.
let pagedOpen = false;

const viewText = (view) => JSON.stringify(view ?? null);

function paneOf(order, step) {
  if (chosenEntry && chosenFor !== viewText(state.view)) chosenEntry = null;
  const entry = entryOf(state.view, chosenEntry, order);
  if (pick.entry !== entry) pick = NO_PICK;
  const p = entry?.startsWith("perspective:") ? perspectiveOf(entry.slice(12)) : null;
  const kind = paneKind(entry, p);
  if (small.matches) return { entry, kind, shown: kind !== "none" && pagedOpen && step !== "hidden", picks: kind !== "none" };
  const shown = step === "full" && kind !== "none" && !isFolded(paneKept(), entry);
  return { entry, kind, shown, picks: shown };
}

export const paneNow = () => pane;
// A folded pane picks nothing: what it picked is not on screen. Up to
// 800 px the pick stays when its page closes.
export const pickedNow = () => (pane.picks ? pickedIn(pick, pane.entry) : []);

// What the pane of `kind` picked, for the list of Forecast and Review.
export const pickedOf = (kind) => (pane.kind === kind ? pickedNow() : []);

function pickClick(id, event) {
  const many = event.ctrlKey || event.metaKey;
  pick = pickOf(pick, pane.entry, id, many);
  if (!many) pagedOpen = false;
  update({});
}

function clearPick() {
  pick = NO_PICK;
  update({});
}

// Whether a project is picked, itself or by a folder above it.
function pickedProject(id) {
  const ids = pickedNow();
  if (ids.includes(id)) return true;
  const folder = byId(state.projects, id)?.folder;
  return Boolean(folder) && ids.some((f) => subtree(state.folders, f).has(folder));
}

// Whether the pick keeps a project in a list of projects (Stuck).
export const pickKeepsProject = (id) => pane.kind !== "projects" || !pickedNow().length || pickedProject(id);

// Whether the pick keeps a task in the open view's list.
function passesPick(status) {
  const ids = pickedNow();
  if (!ids.length) return true;
  if (pane.kind === "projects") return !status.inbox && pickedProject(status.task.project);
  if (pane.kind === "tags") {
    return ids.some((id) => {
      const tags = subtree(state.tags, id);
      return (status.task.tags ?? []).some((t) => tags.has(t.tag));
    });
  }
  return true;
}

// A click on an entry of the bar: another entry opens; the open one folds
// its pane away or brings it back (§5). "Perspectives" opens only its pane.
function barClick(key, view, event) {
  const same = !searching() && pane.entry === key && (key === PERSPECTIVES || !view || viewText(view) === viewText(state.view) || state.view.kind === "project");
  if (same && view?.kind === "everything" && state.view.kind === "project") {
    chooseView(view);
    return;
  }
  if (same && small.matches) {
    pagedOpen = !pagedOpen && pane.kind !== "none";
    update({});
    return;
  }
  pagedOpen = false;
  if (same && sidebarStep() === "full" && pane.kind !== "none") {
    keepPane(withFolded(paneKept(), key, !isFolded(paneKept(), key)));
    update({});
    return;
  }
  if (key === PERSPECTIVES) {
    chosenEntry = PERSPECTIVES;
    chosenFor = viewText(state.view);
    if (searching()) chooseView(state.view);
    else update({});
    return;
  }
  chosenEntry = null;
  chooseView(view);
}

// A perspective opened from the pane "Perspectives" keeps that pane.
function openFromPane(view) {
  chooseView(view);
  if (chosenEntry === PERSPECTIVES) chosenFor = viewText(state.view);
}

// --- Three steps: full, narrow, hidden (ADR 0055) -----------------------

// The step is kept with the window layouts, per kind of view (ADR 0151 §5).
const STEPS = SIDES;
// Up to 800 px the sidebar lies above the list: no narrow step there (§5).
const small = window.matchMedia("(max-width: 800px)");

export function sidebarStep() {
  const chosen = layout().side;
  return small.matches && chosen === "narrow" ? "full" : chosen;
}

function setStep(step) {
  menu = null;
  setSide(step);
  update({});
}

// `[` and the button by the logo: full → narrow → hidden → full.
export function cycleSidebar() {
  const steps = small.matches ? ["full", "hidden"] : STEPS;
  setStep(steps[(steps.indexOf(sidebarStep()) + 1) % steps.length]);
}

// A folder and the folders above it.
function folderPath(folder) {
  const path = new Set();
  for (let id = folder; id && !path.has(id); id = byId(state.folders, id)?.parent) path.add(id);
  return path;
}

// Projects the server found stuck (ADR 0006): active, no next action.
export const stuckProjects = () => state.projectStatuses.filter((p) => p.stuck).map((p) => p.project);
// The projects due for review, oldest date first (ADR 0088 §5).
// Folders, tags and projects due for review, by date, as samu-core has
// them (ADR 0156 §4, §6).
export const reviewItems = () => state.reviews;
export const reviewDue = (id) => state.reviews.some((r) => r.id === id);

export function forecastDay(status) {
  return dayOf(status.task.due) ?? dayOf(status.task.planned);
}

// What each built-in view holds, before the filter (ADR 0025 §6).
// The search as one test, made again only when the search or the trees of
// tags and folders it reads change.
let search = { key: [], test: () => false };
function found(status) {
  const key = [state.searchChips, state.search, state.tags, state.folders];
  if (key.some((k, i) => k !== search.key[i])) search = { key, test: matcher(state.searchChips, state.search) };
  return search.test(status);
}

// The tasks of a block perspective's blocks (ADR 0116 §5), made again
// only when what they read changes.
let unions = { key: [], sets: new Map() };
function blockSet(p) {
  const key = [state.statuses, state.perspectives, state.tags, state.folders];
  if (key.some((k, i) => k !== unions.key[i])) unions = { key, sets: new Map() };
  const own = JSON.stringify([p.blocks, p.dedupe]);
  let made = unions.sets.get(p.id);
  if (!made || made.own !== own) {
    const statuses = state.statuses.filter((s) => !s.outside);
    const shows = perspectiveShows;
    const ids = union(assemble(p, perspectives(), statuses, shows)).map((s) => s.task.id);
    made = { own, set: new Set(ids) };
    unions.sets.set(p.id, made);
  }
  return made.set;
}

// Without `view`, the open view as the list draws it, the pane's pick
// included (ADR 0159 §3); with one, what it holds, as the counts read it.
export function inView(status, view) {
  if (view === undefined) return viewHolds(status, shown()) && passesPick(status);
  return viewHolds(status, view);
}

function viewHolds(status, view) {
  const task = status.task;
  switch (view.kind) {
    // The server says what is in the inbox, orphans among it (ADR 0036 §6).
    case "inbox":
      return status.inbox;
    case "everything":
      return !status.inbox;
    case "project":
      return !status.inbox && task.project === view.project;
    case "today":
      return isOpen(task) && status.today;
    case "flagged":
      return isOpen(task) && task.flagged;
    // ADR 0159 §2: every open task with a tag.
    case "tags":
      return isOpen(task) && (task.tags ?? []).length > 0;
    case "search":
      return found(status);
    // A perspective's chips and free text (ADR 0090 §2); the filter comes
    // after, as for every view.
    case "perspective": {
      const p = perspectiveOf(view.perspective);
      if (isBlocks(p)) return blockSet(p).has(task.id);
      return Boolean(p) && holds(p, status);
    }
    case "forecast": {
      const day = forecastDay(status);
      return isOpen(task) && Boolean(day) && day <= addDays(today(), 7);
    }
    default:
      return false;
  }
}

// What Forecast counts: the open rows of Überfällig and today (ADR 0045).
const forecastNow = () =>
  state.forecast
    .filter((s) => s.section === "overdue" || (s.section === "day" && s.date === today()))
    .flatMap((s) => s.rows)
    .filter((r) => isOpen(r.status.task));

function count(view) {
  if (view.kind === "stuck") return stuckProjects().length;
  if (view.kind === "review") return reviewItems().length;
  if (view.kind === "forecast") return new Set(forecastNow().map((r) => r.status.task.id)).size;
  return state.statuses.filter((s) => inView(s, view) && isOpen(s.task) && s.available).length;
}

// Forecast turns red when something in it is overdue, Markiert orange
// (ADR 0026 §6); the number says it either way.
function countClass(view) {
  if (view.kind === "forecast" && state.forecast.some((s) => s.section === "overdue" && s.rows.length)) return "count overdue";
  if (view.kind === "flagged") return "count flag";
  return "count";
}

// A fixed view in the upper list (ADR 0142 §1): it drags, and all but
// Inbox have a menu to hide it.
function item(view, title, glyph = null) {
  const key = viewKey(view.kind);
  const current = !searching() && pane.entry === key;
  const n = key === PERSPECTIVES ? 0 : count(view);
  return el(
    "li",
    {
      class: ["place-row", current ? "current" : null, menu?.id === key ? "menu-open" : null].filter(Boolean).join(" "),
      ...entryTarget(key, barDrop(view.kind)),
    },
    [
      viewButton(view, title, n, glyph, (event) => barClick(key, key === PERSPECTIVES ? null : view, event)),
      key === INBOX ? null : menuButton(key, "view", tr("Menü für {title}", { title })),
      menu?.id === key
        ? el("div", { class: "place-menu", role: "menu" }, [menuItem(tr("In der Leiste ausblenden"), () => hideInSidebar(key))])
        : null,
    ],
  );
}

// What a task dropped on an entry of the bar does (ADR 0159 §4): Inbox
// takes it out of its project, Flagged flags it, Today plans it for today.
function barDrop(kind) {
  if (kind === "inbox") return taskTarget(null);
  if (kind === "flagged") return taskTarget(null, dropFlag);
  if (kind === "today") return taskTarget(null, () => dropPlanned(today()));
  return null;
}

// --- Dragging in the upper list (ADR 0142 §3) ---------------------------

// The key of the entry dragged from the upper list.
let draggedEntry = null;

// What a row of the upper list does when dragged and dropped on: an entry
// from the list or a perspective from below goes before it, or after it
// in its lower half. `tasks` are the handlers for tasks from the list,
// which come first.
function entryTarget(key, tasks = null) {
  const moving = () => draggedEntry ?? (draggedPerspective ? perspectiveKey(draggedPerspective) : null);
  const after = (event) => {
    const box = event.currentTarget.getBoundingClientRect();
    return event.clientY > box.top + box.height / 2;
  };
  return {
    draggable: "true",
    ondragstart: (event) => {
      if (event.target.closest?.(".place-menu")) return;
      draggedEntry = key;
      menu = null;
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("text/plain", key);
    },
    ondragend: () => {
      draggedEntry = null;
      clearDrop();
    },
    ondragover: (event) => {
      if (tasks && draggedTasks()) return tasks.ondragover(event);
      const moved = moving();
      if (!moved || moved === key) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
      const mark = after(event) ? "drop-after" : "drop-before";
      if (!event.currentTarget.classList.contains(mark)) {
        clearDrop();
        event.currentTarget.classList.add(mark);
      }
    },
    ondragleave: (event) => {
      if (!event.currentTarget.contains(event.relatedTarget)) {
        event.currentTarget.classList.remove("drop-before", "drop-after", "drop-into");
      }
    },
    ondrop: (event) => {
      if (tasks && draggedTasks()) return tasks.ondrop(event);
      const moved = moving();
      clearDrop();
      if (!moved) return;
      event.preventDefault();
      event.stopPropagation();
      draggedEntry = null;
      draggedPerspective = null;
      if (moved === key) return;
      const order = arranged.order.filter((k) => k !== moved);
      const before = after(event) ? (order[order.indexOf(key) + 1] ?? null) : key;
      arrange(moveBefore(arranged, moved, before));
    },
  };
}

export function chooseView(view) {
  pagedOpen = false;
  // A perspective brings its search into the field (ADR 0090 §6).
  const p = view.kind === "perspective" ? perspectiveOf(view.perspective) : null;
  const search = p ? searchOf(p) : { search: "", searchChips: [] };
  $("search-input").value = search.search;
  update({ view, ...search, selected: null, pane: "list" });
}

function viewButton(view, title, n, glyph = null, onclick = null) {
  return el(
    "button",
    {
      type: "button",
      class: "view",
      "data-view": view.kind,
      // The narrow sidebar shows only the icon: the title on hover.
      title: glyph && (sidebarStep() === "narrow" || !paneKept().titles) ? title : null,
      onclick: onclick ?? (() => chooseView(view)),
    },
    [
      glyph ? icon(glyph) : null,
      el("span", { class: "label", text: title }),
      n ? el("span", { class: countClass(view), text: String(n) }) : null,
    ],
  );
}

// --- The tree (ADR 0041) ---------------------------------------------

// The row being typed into: { mode: "new", kind, at } or
// { mode: "rename", id, kind }. One field, kept across redraws, so a
// reload from /events does not take the text from under the cursor.
let draft = null;
let drawing = false;
let committing = false;
const draftInput = el("input", {
  class: "draft",
  autocomplete: "off",
  "aria-label": "Name",
  onkeydown: (event) => {
    if (event.key === "Enter") commitDraft();
    else if (event.key === "Escape") cancelDraft();
    else return;
    event.preventDefault();
    event.stopPropagation();
  },
  onblur: () => {
    if (drawing || committing) return;
    if (draftInput.value.trim()) commitDraft();
    else cancelDraft();
  },
});

// The open row menu: { id, kind }, or { id: "top" } for the "+" above.
let menu = null;
// What is being dragged: { id, kind }.
let drag = null;
let unfoldTimer = null;

const KIND_LIST = {
  project: () => state.projects,
  folder: () => state.folders,
  tag: () => state.tags,
  perspective: () => state.perspectives,
};
const objectOf = (id, kind) => byId(KIND_LIST[kind](), id);
const NEW_PLACEHOLDER = { project: tr("Neues Projekt"), folder: tr("Neuer Ordner"), tag: tr("Neuer Tag"), perspective: tr("Neue Perspektive") };

function startDraft(next) {
  menu = null;
  draft = next;
  if (next.mode === "new" && next.at && state.folded.has(next.at)) toggleFold(next.at);
  const object = next.mode === "rename" ? objectOf(next.id, next.kind) : null;
  draftInput.value = object?.title ?? "";
  draftInput.placeholder = next.mode === "new" ? NEW_PLACEHOLDER[next.kind] : "";
  // `update` draws at once, so the field is in place now.
  update({});
  draftInput.focus();
  draftInput.select();
}

function cancelDraft() {
  draft = null;
  update({});
}

async function commitDraft() {
  const d = draft;
  const title = draftInput.value.trim();
  if (!d || committing) return;
  committing = true;
  try {
    if (!title) {
      draft = null;
    } else if (d.kind === "perspective" && d.mode === "new") {
      // `blocks: true` makes a block perspective whose blocks come next;
      // a list of blocks makes it with them (ADR 0143 §4).
      const { blocks: asBlocks, ...rest } = d.from ?? {};
      const from = Array.isArray(asBlocks) ? { blocks: asBlocks } : rest;
      const id = await createPerspective(title, from);
      if (id) {
        draft = null;
        chooseView({ kind: "perspective", perspective: id });
        // A block perspective is made with its blocks next (ADR 0116 §6).
        if (asBlocks === true) {
          const made = perspectiveOf(id);
          if (made) openBlocks(made);
        }
      }
    } else if (d.kind === "perspective") {
      const object = objectOf(d.id, d.kind);
      if (!object || (await renamePerspective(object, title))) draft = null;
    } else if (d.mode === "new") {
      if (await createPlace(d.kind, title, d.at)) draft = null;
    } else {
      const object = objectOf(d.id, d.kind);
      if (!object || (await renamePlace(object, title))) draft = null;
    }
  } finally {
    committing = false;
  }
  update({});
}

function draftRow(depth) {
  return el("li", { class: "place-row draft-row", style: `padding-left: ${depth * 14}px` }, draftInput);
}

function closeMenu() {
  if (!menu) return;
  menu = null;
  update({});
}

function menuButton(id, kind, label) {
  return el("button", {
    type: "button",
    class: "more",
    "aria-label": label,
    "aria-haspopup": "menu",
    "aria-expanded": menu?.id === id ? "true" : "false",
    text: id === "top" ? "+" : "⋯",
    onclick: (event) => {
      event.stopPropagation();
      menu = menu?.id === id ? null : { id, kind };
      update({});
    },
  });
}

function menuItem(text, action) {
  return el("button", {
    type: "button",
    role: "menuitem",
    text,
    onclick: (event) => {
      event.stopPropagation();
      menu = null;
      action();
    },
  });
}

function placeMenu(id, kind) {
  const items =
    id === "top"
      ? [
          menuItem(tr("Neues Projekt"), () => startDraft({ mode: "new", kind: "project", at: null })),
          menuItem(tr("Neuer Ordner"), () => startDraft({ mode: "new", kind: "folder", at: null })),
        ]
      : kind === "tag"
        ? tagMenuItems(id)
        : [
          ...(kind === "folder"
            ? [
                menuItem(tr("Neues Projekt hier"), () => startDraft({ mode: "new", kind: "project", at: id })),
                menuItem(tr("Neuer Ordner hier"), () => startDraft({ mode: "new", kind: "folder", at: id })),
              ]
            : []),
          ...(reviewDue(id)
            ? [menuItem(tr("Geprüft"), () => api.write(change.reviewed(id)).catch((error) => update({ message: error.message })))]
            : []),
          // ADR 0155 §7: narrow every view to it, or widen again.
          state.focus === id
            ? menuItem(tr("Fokus aufheben"), () => chooseFocus(null))
            : menuItem(tr("Fokussieren"), () => chooseFocus(id)),
          menuItem(tr("Verschieben nach …"), () => openPlacePalette(id, kind)),
          menuItem(tr("Umbenennen"), () => startDraft({ mode: "rename", id, kind })),
          // ADR 0153 §8: a project with its open tasks, as one note.
          ...(kind === "project" && canHandOver() ? [menuItem(tr("Als Notiz übergeben"), () => handOver(id))] : []),
          menuItem(tr("In den Einstellungen"), () => {
            openSettings(null, "places");
            update({ settings: { ...state.settings, place: id } });
          }),
        ];
  return el("div", { class: "place-menu", role: "menu" }, items);
}

// --- Perspectives (ADR 0090 §4) -----------------------------------------

// A new perspective from what is on screen (§5), or an empty one: a row to
// name it in, under the others. The sidebar opens fully for it.
export function startPerspectiveDraft(from = {}) {
  if (sidebarStep() !== "full") setStep("full");
  startDraft({ mode: "new", kind: "perspective", at: null, from });
}

// A few emojis to pick for a perspective, as for a place (ADR 0059 §5).
const PERSPECTIVE_EMOJIS = ["⭐", "🔥", "⏱️", "📅", "🏢", "🏠", "💼", "📞", "🛒", "📚", "🧾", "🌱", "🎯", "🧘", "🚗", "💡"];

function perspectiveMenu(p) {
  const fail = (error) => update({ message: error.message });
  if (menu?.confirm) {
    return el("div", { class: "place-menu", role: "menu" }, [
      menuItem(tr("„{title}“ löschen", { title: p.title }), () => {
        deletePerspective(p).then((ok) => {
          if (ok && state.view.kind === "perspective" && state.view.perspective === p.id) chooseView({ kind: "inbox", project: null });
        });
      }),
      menuItem(tr("Abbrechen"), () => {}),
    ]);
  }
  return el("div", { class: "place-menu", role: "menu" }, [
    menuItem(tr("Umbenennen"), () => startDraft({ mode: "rename", id: p.id, kind: "perspective" })),
    // ADR 0116 §6: a block perspective's blocks; a plain one that is no
    // block of another may become one.
    isBlocks(p) || !isBlockOfAnother(p) ? menuItem(isBlocks(p) ? tr("Blöcke …") : tr("Zu Block-Perspektive …"), () => openBlocks(p)) : null,
    el(
      "div",
      { class: "emoji-row", role: "group", "aria-label": "Icon" },
      [
        ...PERSPECTIVE_EMOJIS.map((emoji) =>
          el("button", {
            type: "button",
            class: emoji === p.icon ? "on" : null,
            "aria-pressed": String(emoji === p.icon),
            text: emoji,
            onclick: (event) => {
              event.stopPropagation();
              menu = null;
              setIcon(p, emoji === p.icon ? null : emoji).catch(fail);
            },
          }),
        ),
        el("button", {
          type: "button",
          title: tr("Kein Icon"),
          "aria-label": tr("Kein Icon"),
          text: "–",
          onclick: (event) => {
            event.stopPropagation();
            menu = null;
            setIcon(p, null).catch(fail);
          },
        }),
        // Any emoji besides the choices, as for folders and projects.
        el("input", {
          class: "emoji-field",
          autocomplete: "off",
          placeholder: tr("Anderes Emoji"),
          "aria-label": tr("Anderes Emoji"),
          value: PERSPECTIVE_EMOJIS.includes(p.icon) ? "" : (p.icon ?? ""),
          onclick: (event) => event.stopPropagation(),
          onkeydown: (event) => {
            if (event.key === "Enter") event.target.blur();
          },
          onchange: (event) => {
            const value = event.target.value.trim() || null;
            if (value && new TextEncoder().encode(value).length > 32) {
              update({ message: tr("Ein Icon ist ein Emoji, höchstens 32 Bytes.") });
              return;
            }
            menu = null;
            if (value !== (p.icon ?? null)) setIcon(p, value).catch(fail);
            else update({});
          },
        }),
      ],
    ),
    arranged.order.includes(perspectiveKey(p.id))
      ? menuItem(tr("Zurück zu den Perspektiven"), () => arrange(toPerspectives(arranged, perspectiveKey(p.id))))
      : menuItem(tr("Zu den Ansichten"), () => arrange(moveBefore(arranged, perspectiveKey(p.id), null))),
    menuItem(tr("In der Leiste ausblenden"), () => hideInSidebar(perspectiveKey(p.id))),
    menuItem(tr("Duplizieren"), () => {
      duplicate(p).then((id) => id && chooseView({ kind: "perspective", perspective: id }));
    }),
    el("button", {
      type: "button",
      role: "menuitem",
      text: tr("Löschen …"),
      onclick: (event) => {
        event.stopPropagation();
        menu = { id: p.id, kind: "perspective", confirm: true };
        update({});
      },
    }),
  ]);
}

// The funnel for a perspective without an emoji.
const FUNNEL = ["M3 5h18l-7 8.5V19l-4 2v-7.5z"];

// Dragging one perspective onto another puts it before that one.
let draggedPerspective = null;

// `upper`: the perspective stands in the upper list (ADR 0142 §1) and
// drags as its entry.
function perspectiveRow(p, upper = false) {
  const view = { kind: "perspective", perspective: p.id };
  const current = upper ? !searching() && pane.entry === perspectiveKey(p.id) : state.view.kind === "perspective" && state.view.perspective === p.id;
  const n = count(view);
  const rowClass = ["place-row", current ? "current" : null, menu?.id === p.id ? "menu-open" : null].filter(Boolean).join(" ");
  return el(
    "li",
    upper ? { class: rowClass, ...entryTarget(perspectiveKey(p.id)) } : {
      class: rowClass,
      draggable: "true",
      ondragstart: (event) => {
        draggedPerspective = p.id;
        menu = null;
        event.dataTransfer.effectAllowed = "move";
        event.dataTransfer.setData("text/plain", p.id);
      },
      ondragend: () => {
        draggedPerspective = null;
        clearDrop();
      },
      ondragover: (event) => {
        if (!draggedPerspective || draggedPerspective === p.id) return;
        event.preventDefault();
        event.dataTransfer.dropEffect = "move";
        if (!event.currentTarget.classList.contains("drop-before")) {
          clearDrop();
          event.currentTarget.classList.add("drop-before");
        }
      },
      ondragleave: (event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) event.currentTarget.classList.remove("drop-before");
      },
      ondrop: (event) => {
        if (!draggedPerspective) return;
        event.preventDefault();
        clearDrop();
        const moved = draggedPerspective;
        draggedPerspective = null;
        if (moved !== p.id) movePerspective(moved, p.id);
      },
    },
    [
      el(
        "button",
        {
          type: "button",
          class: "view",
          "data-view": "perspective",
          title: upper && (sidebarStep() === "narrow" || !paneKept().titles) ? p.title : null,
          onclick: (event) => (upper ? barClick(perspectiveKey(p.id), view, event) : openFromPane(view)),
        },
        [
          p.icon ? el("span", { class: "emoji-icon", text: p.icon }) : icon(FUNNEL),
          el("span", { class: "label", text: p.title }),
          n ? el("span", { class: "count", text: String(n) }) : null,
        ],
      ),
      menuButton(p.id, "perspective", tr("Menü für {title}", { title: p.title })),
      menu?.id === p.id ? perspectiveMenu(p) : null,
    ],
  );
}

function drawPerspectives(step) {
  const renaming = (id) => draft?.mode === "rename" && draft.kind === "perspective" && draft.id === id;
  // ADR 0159 §2: every perspective but the hidden ones.
  const below = new Set(perspectives().map((p) => p.id).filter((id) => !arranged.hidden.includes(perspectiveKey(id))));
  const rows = perspectives()
    .filter((p) => below.has(p.id))
    .map((p) => (renaming(p.id) && step === "full" ? draftRow(0) : perspectiveRow(p)));
  if (step === "full" && draft?.mode === "new" && draft.kind === "perspective") rows.push(draftRow(0));
  const head = $("persp-head");
  // Without one, only the "+" in the head (§4).
  replace(head, [
    el("h2", { text: tr("Perspektiven") }),
    el("button", {
      type: "button",
      class: "more",
      "aria-label": tr("Perspektive anlegen"),
      title: tr("Perspektive anlegen"),
      text: "+",
      onclick: (event) => {
        event.stopPropagation();
        // Plain or of blocks (ADR 0116 §6).
        menu = menu?.id === "persp-new" ? null : { id: "persp-new", kind: "perspective" };
        update({});
      },
    }),
    menu?.id === "persp-new"
      ? el("div", { class: "place-menu", role: "menu" }, [
          menuItem(tr("Perspektive"), () => startPerspectiveDraft({})),
          menuItem(tr("Block-Perspektive"), () => startPerspectiveDraft({ blocks: true })),
        ])
      : null,
  ]);
  replace($("perspectives"), rows);
}

// --- Dragging (ADR 0041 §6) --------------------------------------------

// Tasks from the list drop on a project or the inbox (ADR 0052 §5).
// `drop`: what a drop does instead, on a tag, the flag or a day (ADR 0159 §4).
function taskTarget(project, drop = () => dropTasks(project)) {
  return {
    ondragover: (event) => {
      if (!draggedTasks()) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
      if (!event.currentTarget.classList.contains("drop-into")) {
        clearDrop();
        event.currentTarget.classList.add("drop-into");
      }
    },
    ondragleave: (event) => {
      if (!event.currentTarget.contains(event.relatedTarget)) event.currentTarget.classList.remove("drop-into");
    },
    ondrop: (event) => {
      clearDrop();
      if (!draggedTasks()) return;
      event.preventDefault();
      drop();
    },
  };
}

function clearDrop() {
  for (const node of document.querySelectorAll("#sidebar .drop-before, #sidebar .drop-after, #sidebar .drop-into")) {
    node.classList.remove("drop-before", "drop-after", "drop-into");
  }
}

// Where a drop over `row` (a project or folder) at `event` would go, or
// null when it may not.
function dropZone(event, row) {
  if (!drag || drag.id === row.id) return null;
  // Tags move among tags only, projects and folders among themselves.
  if ((drag.kind === "tag") !== (row.kind === "tag")) return null;
  const box = event.currentTarget.getBoundingClientRect();
  const y = (event.clientY - box.top) / box.height;
  const nests = drag.kind === "folder" || drag.kind === "tag";
  if ((row.kind === "folder" || row.kind === "tag") && y > 1 / 3 && y < 2 / 3) {
    if (nests && subtree(KIND_LIST[drag.kind](), drag.id).has(row.id)) return null;
    return "into";
  }
  const zone = y < 0.5 ? "before" : "after";
  const parent = placeOf(objectOf(row.id, row.kind), row.kind);
  if (nests && parent && subtree(KIND_LIST[drag.kind](), drag.id).has(parent)) return null;
  return zone;
}

// The id of the sibling that follows `id` among its kind at its place,
// leaving out what is being dragged.
function nextSibling(id, kind) {
  const object = objectOf(id, kind);
  const at = placeOf(object, kind);
  const list = KIND_LIST[kind]()
    .filter((o) => placeOf(o, kind) === at && o.id !== drag.id)
    .sort(byPosition);
  return list[list.findIndex((o) => o.id === id) + 1]?.id ?? null;
}

function dropOn(zone, row) {
  const object = objectOf(drag.id, drag.kind);
  if (!object) return;
  if (zone === "into") {
    movePlace(object, drag.kind, row.id);
    return;
  }
  const parent = placeOf(objectOf(row.id, row.kind), row.kind);
  if (row.kind !== drag.kind) {
    movePlace(object, drag.kind, parent);
    return;
  }
  movePlace(object, drag.kind, parent, zone === "before" ? row.id : nextSibling(row.id, row.kind));
}

function draggable(row) {
  return {
    draggable: "true",
    "data-id": row.id,
    ondragstart: (event) => {
      drag = row;
      menu = null;
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("text/plain", row.id);
    },
    ondragend: () => {
      drag = null;
      clearTimeout(unfoldTimer);
      clearDrop();
    },
    ondragover: (event) => {
      if (draggedTasks()) {
        taskOver(event, row);
        return;
      }
      const zone = dropZone(event, row);
      if (!zone) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
      const node = event.currentTarget;
      if (!node.classList.contains(`drop-${zone}`)) {
        clearDrop();
        node.classList.add(`drop-${zone}`);
        clearTimeout(unfoldTimer);
        if (zone === "into" && state.folded.has(row.id)) {
          unfoldTimer = setTimeout(() => state.folded.has(row.id) && drag && toggleFold(row.id), 700);
        }
      }
    },
    ondragleave: (event) => {
      if (!event.currentTarget.contains(event.relatedTarget)) event.currentTarget.classList.remove("drop-before", "drop-after", "drop-into");
    },
    ondrop: (event) => {
      if (draggedTasks()) {
        clearDrop();
        if (row.kind !== "project" && row.kind !== "tag") return;
        event.preventDefault();
        if (row.kind === "tag") dropTag(row.id);
        else dropTasks(row.id);
        return;
      }
      const zone = dropZone(event, row);
      clearDrop();
      if (!zone) return;
      event.preventDefault();
      dropOn(zone, row);
    },
  };
}

// A project takes the tasks; a folder takes none but opens when one holds
// over it a moment.
function taskOver(event, row) {
  const node = event.currentTarget;
  if (row.kind === "folder") {
    if (state.folded.has(row.id) && !node.dataset.unfolding) {
      clearTimeout(unfoldTimer);
      node.dataset.unfolding = "1";
      unfoldTimer = setTimeout(() => state.folded.has(row.id) && draggedTasks() && toggleFold(row.id), 700);
    }
    return;
  }
  event.preventDefault();
  event.dataTransfer.dropEffect = "move";
  if (!node.classList.contains("drop-into")) {
    clearDrop();
    node.classList.add("drop-into");
  }
}

// In the projects pane of every entry but "Projects" a click picks (§3).
const picking = () => pane.kind === "projects" && pane.entry !== "view:everything";

// The projects of the pane under its status filter (ADR 0159 §2): the open
// ones the server says the scope shows, and for completed or dropped the
// closed ones in folders the scope shows.
function projectsShown() {
  if (picking()) {
    const hits = projectHits();
    return state.projects.filter((p) => hits.has(p.id));
  }
  const status = paneKept().status;
  const open = state.projectStatuses.map((s) => s.project).filter((p) => status === "all" || projectIn(status, p));
  if (status === "remaining" || status === "active" || status === "on_hold") return open;
  const visible = new Set(state.shownFolders);
  const closed = state.projects.filter(
    (p) => (p.status === "completed" || p.status === "dropped") && projectIn(status, p) && (!p.folder || visible.has(p.folder)),
  );
  return [...open, ...closed];
}

// The projects with hits in the open view, for the pane of every entry
// but "Projects" (ADR 0159 §2): a project id to the ids of its tasks the
// view and the filter keep; Stuck has the stuck projects, without tasks.
function projectHits() {
  const hits = new Map();
  if (pane.entry === "view:stuck") {
    for (const p of stuckProjects()) hits.set(p.id, new Set());
    return hits;
  }
  const view = shown();
  for (const s of state.statuses) {
    if (s.inbox || !s.task.project || !viewHolds(s, view) || !filterKeeps(s)) continue;
    if (!hits.has(s.task.project)) hits.set(s.task.project, new Set());
    hits.get(s.task.project).add(s.task.id);
  }
  return hits;
}

const STATUS_TITLES = {
  remaining: () => tr("Verbleibend"),
  active: () => tr("Aktiv"),
  on_hold: () => tr("Ruht"),
  completed: () => tr("Erledigt"),
  dropped: () => tr("Verworfen"),
  all: () => tr("Alle"),
};

function statusFilter() {
  const now = paneKept().status;
  return el(
    "select",
    {
      class: "pane-status",
      "aria-label": tr("Projekte nach Status"),
      title: tr("Projekte nach Status"),
      onchange: (event) => {
        keepPane({ ...paneKept(), status: event.target.value });
        update({});
      },
    },
    Object.entries(STATUS_TITLES).map(([value, title]) => el("option", { value, text: title(), selected: value === now })),
  );
}

function treeHead() {
  return [
    el("h2", { text: tr("Projekte") }),
    picking() ? null : statusFilter(),
    menuButton("top", null, tr("Projekt oder Ordner anlegen")),
    menu?.id === "top" ? placeMenu("top", null) : null,
  ];
}

function wireTreeHead() {
  const head = $("tree-head");
  head.addEventListener("dragover", (event) => {
    if (!drag) return;
    event.preventDefault();
    clearDrop();
    head.classList.add("drop-into");
  });
  head.addEventListener("dragleave", (event) => {
    if (!head.contains(event.relatedTarget)) head.classList.remove("drop-into");
  });
  head.addEventListener("drop", (event) => {
    clearDrop();
    if (!drag) return;
    event.preventDefault();
    const object = objectOf(drag.id, drag.kind);
    if (object) movePlace(object, drag.kind, null);
  });
}

// `plain`: a row in the flyout of the narrow sidebar, which neither drags
// places nor has their menu (ADR 0055 §3).
function folderRow(folder, depth, total, plain = false) {
  const folded = state.folded.has(folder.id);
  const row = { id: folder.id, kind: "folder" };
  return el(
    "li",
    {
      // ADR 0094 §8: a quiet mark on what only its own scope shows.
      // ADR 0155 §7: the folders above the focus stand greyed, as its path.
      class: [
        "place-row",
        "folder",
        picking() && pickedNow().includes(folder.id) ? "current" : null,
        folder.own_scope ? "scope-only" : null,
        reviewDue(folder.id) ? "review-due" : null,
        menu?.id === folder.id ? "menu-open" : null,
        state.focus && focusPath(state.focus, state).has(folder.id) ? "focus-path" : null,
      ]
        .filter(Boolean)
        .join(" "),
      title: onlyIn(folder),
      style: depth ? `padding-left: ${depth * 14}px` : null,
      ...(plain ? {} : draggable(row)),
    },
    [
      el("button", {
        type: "button",
        class: "fold",
        "aria-expanded": folded ? "false" : "true",
        "aria-label": folded ? tr("{title} aufklappen", { title: folder.title }) : tr("{title} zuklappen", { title: folder.title }),
        text: folded ? "▸" : "▾",
        onclick: () => toggleFold(folder.id),
      }),
      el("button", { type: "button", class: "folder-title", onclick: (event) => (picking() ? pickClick(folder.id, event) : toggleFold(folder.id)) }, [
        el("span", { class: "label", text: folder.title }),
        folded && total ? el("span", { class: "count", text: String(total) }) : null,
      ]),
      plain ? null : menuButton(folder.id, "folder", tr("Menü für {title}", { title: folder.title })),
      !plain && menu?.id === folder.id ? placeMenu(folder.id, "folder") : null,
    ],
  );
}

function projectRow(project, depth, plain = false, n = undefined) {
  const held = project.status === "on_hold";
  const title = held ? `${project.title} · ruht` : project.title;
  const view = { kind: "project", project: project.id };
  const current = picking()
    ? pickedNow().includes(project.id)
    : !searching() && state.view.kind === "project" && state.view.project === project.id;
  return el(
    "li",
    {
      class: [
        "place-row",
        current ? "current" : null,
        held ? "held" : null,
        reviewDue(project.id) ? "review-due" : null,
        project.own_scope ? "scope-only" : null,
        menu?.id === project.id ? "menu-open" : null,
      ]
        .filter(Boolean)
        .join(" "),
      title: onlyIn(project),
      style: depth ? `padding-left: ${depth * 14}px` : null,
      ...(plain ? taskTarget(project.id) : draggable({ id: project.id, kind: "project" })),
    },
    [
      viewButton(view, title, n ?? count(view), null, picking() ? (event) => pickClick(project.id, event) : null),
      plain ? null : menuButton(project.id, "project", tr("Menü für {title}", { title: project.title })),
      !plain && menu?.id === project.id ? placeMenu(project.id, "project") : null,
    ],
  );
}

// --- The panes besides projects and perspectives (ADR 0159 §2) -----------

function drawPaneBody() {
  const body = $("pane-body");
  if (!pane.shown) replace(body);
  else if (pane.kind === "tags") replace(body, tagPane());
  else if (pane.kind === "days") replace(body, daysPane());
  else if (pane.kind === "calendar") replace(body, calendarPane());
  else if (pane.kind === "review") replace(body, reviewPane());
  else replace(body);
}

// A row of a pane that picks: `id` is what it picks, `depth` its indent.
// `own`: the row's own drag handlers and menu, in place of `drop`.
// The labels of the pane's rows, for the chip of the pick when the pane is
// not on screen.
const pickLabels = new Map();

function pickRow(id, label, n, { depth = 0, fold = null, drop = null, extra = null, own = null, menuOf = null } = {}) {
  pickLabels.set(id, label);
  const picked = pickedNow().includes(id);
  return el(
    "li",
    {
      class: ["place-row", picked ? "current" : null, menu?.id === id ? "menu-open" : null].filter(Boolean).join(" "),
      style: depth ? `padding-left: ${depth * 14}px` : null,
      ...(own ?? (drop ? taskTarget(null, drop) : {})),
    },
    [
      fold,
      el("button", { type: "button", class: "view", "aria-pressed": String(picked), onclick: (event) => pickClick(id, event) }, [
        el("span", { class: "label", text: label }),
        extra,
        n ? el("span", { class: "count", text: String(n) }) : null,
      ]),
      ...(menuOf ?? []),
    ],
  );
}

// The menu of a tag in the pane of Tags.
function tagMenuItems(id) {
  return [
    menuItem(tr("Neuer Tag hier"), () => startDraft({ mode: "new", kind: "tag", at: id })),
    // ADR 0155 §7: narrow every view to it, or widen again.
    state.focus === id ? menuItem(tr("Fokus aufheben"), () => chooseFocus(null)) : menuItem(tr("Fokussieren"), () => chooseFocus(id)),
    menuItem(tr("Umbenennen"), () => startDraft({ mode: "rename", id, kind: "tag" })),
    menuItem(tr("In den Einstellungen"), () => openSettings(null, "tags")),
  ];
}

function foldButton(id, title, hasChildren) {
  if (!hasChildren) return el("span", { class: "fold-room" });
  const folded = state.folded.has(id);
  return el("button", {
    type: "button",
    class: "fold",
    "aria-expanded": folded ? "false" : "true",
    "aria-label": folded ? tr("{title} aufklappen", { title }) : tr("{title} zuklappen", { title }),
    text: folded ? "▸" : "▾",
    onclick: () => toggleFold(id),
  });
}

// The tag tree, only the tags with tasks the list of the open view shows,
// each with their count; a tag counts what its tags below have. Beside
// Tags it is the whole tree, where tags are made, renamed and moved.
function tagPane() {
  const managing = pane.entry === "view:tags";
  const view = shown();
  const tags = new Map(state.tags.map((t) => [t.id, t]));
  const under = new Map();
  for (const s of state.statuses) {
    if (!viewHolds(s, view) || !filterKeeps(s)) continue;
    for (const { tag } of s.task.tags ?? []) {
      const seen = new Set();
      for (let id = tag; id && !seen.has(id); id = tags.get(id)?.parent) {
        seen.add(id);
        if (!under.has(id)) under.set(id, new Set());
        under.get(id).add(s.task.id);
      }
    }
  }
  const children = (parent) =>
    state.tags
      .filter((t) => (t.parent ?? null) === parent && t.status !== "dropped" && (managing || under.has(t.id)))
      .sort(byPosition);
  const renaming = (id) => managing && draft?.mode === "rename" && draft.kind === "tag" && draft.id === id;
  const drafting = (at) => managing && draft?.mode === "new" && draft.kind === "tag" && draft.at === at;
  const rows = [];
  const walk = (parent, depth, seen) => {
    for (const tag of children(parent)) {
      if (seen.has(tag.id)) continue;
      seen.add(tag.id);
      const below = children(tag.id).length > 0 || drafting(tag.id);
      if (renaming(tag.id)) rows.push(draftRow(depth));
      else
        rows.push(
          pickRow(tag.id, tag.title, under.get(tag.id)?.size ?? 0, {
            depth,
            fold: foldButton(tag.id, tag.title, below),
            drop: () => dropTag(tag.id),
            own: managing ? draggable({ id: tag.id, kind: "tag" }) : null,
            menuOf: managing
              ? [
                  menuButton(tag.id, "tag", tr("Menü für {title}", { title: tag.title })),
                  menu?.id === tag.id ? placeMenu(tag.id, "tag") : null,
                ]
              : null,
          }),
        );
      if (below && !state.folded.has(tag.id)) walk(tag.id, depth + 1, seen);
    }
    if (drafting(parent)) rows.push(draftRow(depth));
  };
  walk(null, 0, new Set());
  const head = managing
    ? [
        el("h2", { text: tr("Tags") }),
        el("button", {
          type: "button",
          class: "more",
          "aria-label": tr("Tag anlegen"),
          title: tr("Tag anlegen"),
          text: "+",
          onclick: (event) => {
            event.stopPropagation();
            startDraft({ mode: "new", kind: "tag", at: null });
          },
        }),
      ]
    : el("h2", { text: tr("Tags") });
  return [
    el("div", { class: "tree-head" }, head),
    el("ul", { class: "pane-list" }, rows.length ? rows : el("li", { class: "empty", text: tr("Keine Tags mit Treffern") })),
  ];
}

// The key of a section of Forecast: its day, or overdue, flagged, later.
export const forecastKey = (section) => (section.section === "day" ? section.date : section.section);

// The days of Forecast as tiles under each other: overdue, today and the
// next days, later; a task dropped on a day is planned for it.
function daysPane() {
  const now = today();
  const days = state.accountSettings?.forecast_days ?? 7;
  const of = (key) => state.forecast.find((s) => forecastKey(s) === key);
  const row = (key, label, drop = null) => {
    const section = of(key);
    const dated = Boolean(section?.appointments?.length);
    return pickRow(key, label, section?.rows.length ?? 0, {
      drop,
      extra: el("span", { class: dated ? "dated" : "dated none", "aria-hidden": "true" }),
    });
  };
  const rows = [];
  if (of("overdue")) rows.push(row("overdue", tr("Überfällig")));
  for (let i = 0; i <= days; i += 1) {
    const key = addDays(now, i);
    rows.push(row(key, i === 0 ? tr("Heute") : shortDay({ date: key }), () => dropPlanned(key)));
  }
  if (of("later")) rows.push(row("later", tr("Später")));
  return [el("div", { class: "tree-head" }, el("h2", { text: tr("Tage") })), el("ul", { class: "pane-list days" }, rows)];
}

// The month the calendar pane shows, its first day; null follows the
// calendar's day.
let paneMonth = null;

const firstOf = (day) => `${day.slice(0, 8)}01`;
function monthStep(first, n) {
  const d = new Date(`${first}T12:00:00`);
  d.setMonth(d.getMonth() + n, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-01`;
}

// A small month to jump to a day, and the calendars with a switch each
// (ADR 0159 §2). A task dropped on a day is planned for it.
function calendarPane() {
  const shownDay = calendarChoice().day ?? today();
  const first = paneMonth ?? firstOf(shownDay);
  const weekday = (day) => (new Date(`${day}T12:00:00`).getDay() + 6) % 7;
  const start = addDays(first, -weekday(first));
  const names = Array.from({ length: 7 }, (_, i) =>
    new Intl.DateTimeFormat(locale(), { weekday: "narrow" }).format(new Date(`${addDays(start, i)}T12:00:00`)),
  );
  const cells = [];
  for (let i = 0; i < 42; i += 1) {
    const day = addDays(start, i);
    if (i >= 35 && day.slice(0, 7) !== first.slice(0, 7)) break;
    cells.push(
      el("button", {
        type: "button",
        class: [
          "mini-day",
          day.slice(0, 7) === first.slice(0, 7) ? null : "other",
          day === today() ? "today" : null,
          day === shownDay ? "current" : null,
        ]
          .filter(Boolean)
          .join(" "),
        text: String(Number(day.slice(8))),
        "aria-label": shortDay({ date: day }),
        onclick: () => {
          paneMonth = null;
          setCalendarChoice({ day: day === today() ? today() : day });
        },
        ...taskTarget(null, () => dropPlanned(day)),
      }),
    );
  }
  const step = (n) => () => {
    paneMonth = monthStep(first, n);
    update({});
  };
  const title = new Intl.DateTimeFormat(locale(), { month: "long", year: "numeric" }).format(new Date(`${first.slice(0, 8)}15T12:00:00`));
  const off = new Set(paneKept().calendarsOff);
  const calendars = [...state.calendars].sort(byPosition).map((c) =>
    el("li", { class: "place-row calendar-row" }, [
      el("label", { class: "check" }, [
        el("input", {
          type: "checkbox",
          checked: !off.has(c.id),
          onchange: (event) => {
            const now = paneKept().calendarsOff.filter((id) => id !== c.id);
            keepPane({ ...paneKept(), calendarsOff: event.target.checked ? now : [...now, c.id] });
            update({});
          },
        }),
        tinted(el("span", { class: "swatch cal-swatch", "aria-hidden": "true" }), c.id),
        el("span", { class: "label", text: c.title }),
      ]),
    ]),
  );
  return [
    el("div", { class: "mini-month" }, [
      el("div", { class: "mini-head" }, [
        el("button", { type: "button", class: "mini-step", "aria-label": tr("Voriger Monat"), text: "‹", onclick: step(-1) }),
        el("span", { class: "mini-title", text: title }),
        el("button", { type: "button", class: "mini-step", "aria-label": tr("Nächster Monat"), text: "›", onclick: step(1) }),
      ]),
      el("div", { class: "mini-grid" }, [...names.map((n) => el("span", { class: "mini-name", text: n })), ...cells]),
    ]),
    el("div", { class: "tree-head" }, el("h2", { text: tr("Kalender") })),
    el("ul", { class: "pane-list" }, calendars.length ? calendars : el("li", { class: "empty", text: tr("Kein Kalender") })),
  ];
}

// What is due for review, under a heading per kind; a click narrows the
// list to the picked ones.
function reviewPane() {
  const lists = { project: state.projects, folder: state.folders, tag: state.tags };
  const heads = { project: tr("Projekte"), folder: tr("Ordner"), tag: tr("Tags") };
  const parts = [];
  for (const kind of ["project", "folder", "tag"]) {
    const rows = reviewItems()
      .filter((r) => r.kind === kind)
      .map((r) => {
        const object = byId(lists[kind], r.id);
        if (!object) return null;
        const label = kind === "tag" ? `@${object.title}` : [object.icon, object.title].filter(Boolean).join(" ");
        return pickRow(r.id, label, 0);
      })
      .filter(Boolean);
    if (rows.length) parts.push(el("div", { class: "tree-head" }, el("h2", { text: heads[kind] })), el("ul", { class: "pane-list" }, rows));
  }
  return parts.length ? parts : el("p", { class: "empty", text: tr("Kein Review fällig.") });
}

// Building the rows moves the draft field into a new row, which takes its
// focus: while drawing, its blur is not a leaving.
export function renderSidebar() {
  const focused = document.activeElement === draftInput;
  drawing = true;
  try {
    drawSidebar();
  } finally {
    drawing = false;
  }
  if (focused && draftInput.isConnected && document.activeElement !== draftInput) draftInput.focus();
}

function drawSidebar() {
  const step = sidebarStep();
  document.body.dataset.sidebar = step;
  // The upper list (ADR 0142 §1): what is hidden stands nowhere.
  arranged = loadArrangement(perspectives().map((p) => p.id));
  pane = paneOf(arranged.order.filter((key) => !arranged.hidden.includes(key)), step);
  document.body.dataset.sidePane = pane.shown ? pane.kind : "none";
  document.body.dataset.barTitles = step === "full" && paneKept().titles ? "on" : "off";
  const renamingPerspective = (id) => step === "full" && draft?.mode === "rename" && draft.kind === "perspective" && draft.id === id;
  replace(
    $("views"),
    arranged.order
      .filter((key) => !arranged.hidden.includes(key))
      .map((key) => {
        const what = parseKey(key);
        if (what.kind === "perspective") {
          const p = perspectiveOf(what.id);
          if (!p) return null;
          return renamingPerspective(p.id) ? draftRow(0) : perspectiveRow(p, true);
        }
        const v = ENTRIES.find((one) => one.kind === what.view);
        return v ? item({ kind: v.kind, project: null }, v.title, v.icon) : null;
      }),
  );
  if (pane.shown && pane.kind === "perspectives") drawPerspectives(step);
  else {
    replace($("persp-head"));
    replace($("perspectives"));
  }
  const rows = [];
  // The open projects and the folders the server says the scope shows
  // (ADR 0035 §5, ADR 0037 §4); an empty folder among them.
  const shown = projectsShown();
  // In a pane that picks, only the folders above a project with hits, and
  // the hits for counts.
  const hits = picking() ? projectHits() : null;
  const hitsOf = (id) => hits?.get(id)?.size ?? 0;
  const holding = hits ? new Set(shown.flatMap((p) => [...folderPath(p.folder)])) : null;
  const projectsIn = (folder) => shown.filter((p) => (p.folder ?? null) === folder).sort(byPosition);
  const visible = new Set(state.shownFolders);
  const renaming = (id) => draft?.mode === "rename" && draft.id === id;
  const drafting = (kind, at) => draft?.mode === "new" && draft.kind === kind && draft.at === at;
  // What a folded folder sums up: the counts of the projects below it.
  const total = (folder) => {
    const below = subtree(state.folders, folder);
    return shown
      .filter((p) => p.folder && below.has(p.folder))
      .reduce((sum, p) => sum + (hits ? hitsOf(p.id) : count({ kind: "project", project: p.id })), 0);
  };
  const walk = (folder, depth, seen, into = rows, plain = false) => {
    for (const child of state.folders.filter((f) => (f.parent ?? null) === folder).sort(byPosition)) {
      if (seen.has(child.id) || !(holding ? holding.has(child.id) : visible.has(child.id))) continue;
      seen.add(child.id);
      into.push(renaming(child.id) && !plain ? draftRow(depth) : folderRow(child, depth, total(child.id), plain));
      if (!state.folded.has(child.id)) walk(child.id, depth + 1, seen, into, plain);
    }
    if (!plain && drafting("folder", folder)) into.push(draftRow(depth));
    for (const project of projectsIn(folder)) {
      into.push(renaming(project.id) && !plain ? draftRow(depth) : projectRow(project, depth, plain, hits ? hitsOf(project.id) : undefined));
    }
    if (!plain && drafting("project", folder)) into.push(draftRow(depth));
  };
  drawPaneBody();
  drawPickChip();
  if (!pane.shown || pane.kind !== "projects") {
    replace($("tree-head"));
    replace($("tree"));
    return;
  }
  walk(null, 0, new Set());
  replace($("tree-head"), treeHead());
  replace($("tree"), rows.length || !hits ? rows : el("li", { class: "empty", text: tr("Keine Projekte mit Treffern") }));
}

// Up to 800 px the pane is a page that closes on a pick (§7): above the
// list a chip names what is picked, and its × clears it.
function drawPickChip() {
  const ids = small.matches && !pane.shown ? pickedNow() : [];
  const box = $("pick-chip");
  box.hidden = !ids.length;
  if (!ids.length) return replace(box);
  const name = (id) => pickLabels.get(id) ?? (byId(state.projects, id) ?? byId(state.folders, id) ?? byId(state.tags, id))?.title ?? "?";
  const label = ids.map(name).join(", ");
  replace(box, [
    el("button", { type: "button", class: "pick-name", title: tr("Spalte öffnen"), text: label, onclick: () => { pagedOpen = true; update({}); } }),
    el("button", { type: "button", class: "remove", "aria-label": tr("Auswahl aufheben"), title: tr("Auswahl aufheben"), text: "×", onclick: clearPick }),
  ]);
}

// Once at the start: the menu closes on Esc and on a click beside it, and
// the heading takes drops for the top level.
export function wireSidebar() {
  wireTreeHead();
  // A redraw during a drag can take the dragged row away, and its dragend
  // with it: the end of any drop forgets the drag as well.
  const forget = () => setTimeout(() => {
    drag = null;
    forgetDrag();
    clearTimeout(unfoldTimer);
    clearDrop();
  });
  document.addEventListener("drop", forget, true);
  document.addEventListener("dragend", forget, true);
  document.addEventListener("click", (event) => {
    if (menu && !event.target.closest(".place-menu, .more")) closeMenu();
  });
  document.addEventListener("keydown", (event) => {
    if (menu && event.key === "Escape") {
      event.stopPropagation();
      closeMenu();
    } else if (pagedOpen && event.key === "Escape") {
      event.stopPropagation();
      pagedOpen = false;
      update({});
    } else if (pickedNow().length && event.key === "Escape" && !event.target.closest?.("input, textarea, select, [contenteditable]")) {
      event.stopPropagation();
      clearPick();
    }
  }, true);
  $("sidebar-toggle").addEventListener("click", cycleSidebar);
  $("sidebar-show").addEventListener("click", () => setStep("full"));
  small.addEventListener("change", () => update({}));
}
