// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// A strip of tasks beside a view (ADR 0149 §6, ADR 0152 §2): a list with
// a search of its own in the syntax of the search field, more rows as it
// scrolls, folded to a narrow bar with a count, its width dragged. The
// matrix has one for what is not sorted yet, the calendar one for what is
// not planned at a time.
//
// The caller says what is in it and what a drop on it means:
//   store      the key in localStorage, one per kind of view
//   key        the view inside that store
//   title      the heading
//   cls        a class of the caller's beside `task-strip`
//   attrs      further attributes of the strip
//   order      a comparer of statuses, or null for the order handed in
//   row(s)     one row, an `li`
//   drop       the handlers that make the strip the target of a drop
//   empty      what an empty strip says
//   above      a node between the head and the search, or null
//
// What a browser remembers per view: the strip folded and its width. Its
// search lasts as long as the page.

import { el } from "./dom.js";
import { tr } from "./i18n.js";
import { matcher, searchFrom } from "./query.js";
import { update } from "./state.js";

const MIN_WIDTH = 180;
const MAX_WIDTH = 640;
const DEFAULT_WIDTH = 280;
const PAGE = 50;

// --- What the browser keeps ----------------------------------------------

const kept = new Map();
function all(store) {
  if (!kept.has(store)) {
    try {
      kept.set(store, JSON.parse(localStorage.getItem(store)) ?? {});
    } catch {
      kept.set(store, {});
    }
  }
  return kept.get(store);
}

export const keptFor = (store, key) => all(store)[key] ?? {};

export function keep(store, key, patch) {
  kept.set(store, { ...all(store), [key]: { ...keptFor(store, key), ...patch } });
  try {
    localStorage.setItem(store, JSON.stringify(kept.get(store)));
  } catch {
    // Private mode: it lasts as long as the page.
  }
  update({});
}

// The search of a strip and how many rows it shows, per store and view.
const searches = new Map();
const pages = new Map();
// On a narrow screen the strip lies folded above its view until it is
// opened; nothing keeps that.
const openedNarrow = new Set();
const narrow = () => globalThis.matchMedia?.("(max-width: 800px)").matches ?? false;
const at = (store, key) => `${store}\n${key}`;

export const stripFolded = (store, key) => (narrow() ? !openedNarrow.has(at(store, key)) : Boolean(keptFor(store, key).folded));

export function toggleStrip(store, key) {
  if (narrow()) {
    if (!openedNarrow.delete(at(store, key))) openedNarrow.add(at(store, key));
    update({});
  } else keep(store, key, { folded: !keptFor(store, key).folded });
}

export const widthOf = (store, key) => Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, Number(keptFor(store, key).width) || DEFAULT_WIDTH));

// --- The strip ------------------------------------------------------------

export function strip(opts, statuses) {
  const { store, key, title } = opts;
  const where = at(store, key);
  const folded = stripFolded(store, key);
  const toggle = () => toggleStrip(store, key);
  const fold = el("button", {
    type: "button",
    class: "fold",
    "aria-label": folded ? tr("aufklappen") : tr("zuklappen"),
    "aria-expanded": String(!folded),
    text: folded ? "▸" : "▾",
    onclick: toggle,
  });
  const head = el("div", { class: "strip-head" }, [fold, el("h3", { text: title, onclick: toggle }), el("span", { class: "count", text: String(statuses.length) })]);
  const cls = `task-strip${opts.cls ? ` ${opts.cls}` : ""}`;
  const attrs = { "aria-label": title, ...(opts.attrs ?? {}), ...(opts.drop ?? {}) };
  if (folded) return el("aside", { class: `${cls} folded`, ...attrs }, [head]);

  const line = searches.get(where) ?? "";
  const { searchChips, search } = searchFrom(line);
  const fits = matcher(searchChips, search);
  const hits = line.trim() ? statuses.filter(fits) : [...statuses];
  if (opts.order) hits.sort(opts.order);
  const limit = pages.get(where) ?? PAGE;
  const drawn = hits.slice(0, limit);
  const rest = hits.length - drawn.length;
  const more = () => {
    pages.set(where, limit + PAGE);
    update({});
  };
  const field = el("input", {
    type: "search",
    class: "strip-search",
    value: line,
    placeholder: tr("Im Streifen suchen …"),
    "aria-label": tr("Im Streifen suchen …"),
    title: tr("Suche, wie im Suchfeld"),
    oninput: (event) => {
      searches.set(where, event.target.value);
      pages.delete(where);
      update({});
    },
    // The keys of the page are not meant while typing here.
    onkeydown: (event) => {
      event.stopPropagation();
      if (event.key === "Escape" && event.target.value) {
        searches.delete(where);
        pages.delete(where);
        update({});
      } else if (event.key === "Escape") event.target.blur();
    },
  });
  return el("aside", { class: cls, ...attrs }, [
    head,
    opts.above ?? null,
    field,
    el(
      "div",
      {
        class: "strip-scroll",
        "data-scroll": "strip",
        // A strip can hold most of what there is: more of it as it scrolls.
        onscroll: (event) => {
          const box = event.currentTarget;
          if (rest > 0 && box.scrollTop + box.clientHeight >= box.scrollHeight - 80) more();
        },
      },
      [
        drawn.length ? el("ul", { class: "rows" }, drawn.map(opts.row)) : el("p", { class: "empty", text: line.trim() ? tr("Kein Treffer.") : opts.empty }),
        rest > 0 ? el("button", { type: "button", class: "link strip-more", text: tr("Mehr ({rest})", { rest }), onclick: more }) : null,
      ],
    ),
  ]);
}

// The bar between the strip and its view: dragging it sets the strip's
// width, a double click the default, ← → by the keyboard. `root()` is the
// node that carries `--strip`.
export function resizer(store, key, root) {
  const set = (width) => keep(store, key, { width: Math.round(Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, width))) });
  return el("div", {
    class: "resizer strip-resizer",
    role: "separator",
    "aria-orientation": "vertical",
    "aria-label": tr("Breite des Streifens"),
    title: tr("Ziehen: Breite des Streifens; Doppelklick: zurücksetzen"),
    tabindex: "0",
    ondblclick: () => keep(store, key, { width: DEFAULT_WIDTH }),
    onkeydown: (event) => {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      event.preventDefault();
      event.stopPropagation();
      set(widthOf(store, key) + (event.key === "ArrowLeft" ? -20 : 20));
    },
    onpointerdown: (event) => {
      event.preventDefault();
      const bar = event.currentTarget;
      const from = event.clientX;
      const start = widthOf(store, key);
      let width = start;
      bar.setPointerCapture?.(event.pointerId);
      bar.classList.add("dragging");
      const move = (e) => {
        width = Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, start + e.clientX - from));
        // The page is drawn anew only when the bar is let go.
        root().style.setProperty("--strip", `${width}px`);
      };
      const up = () => {
        bar.removeEventListener("pointermove", move);
        bar.removeEventListener("pointerup", up);
        bar.removeEventListener("pointercancel", up);
        bar.classList.remove("dragging");
        if (width !== start) set(width);
      };
      bar.addEventListener("pointermove", move);
      bar.addEventListener("pointerup", up);
      bar.addEventListener("pointercancel", up);
    },
  });
}

// What a view drawn anew would lose of its strip: the focus and caret of
// the search, and the focus of the bar. Taken from the old node `before`
// (null when the view is another one); the function returned puts it
// back into the new one.
export function keepStrip(before) {
  const active = globalThis.document?.activeElement;
  const inside = Boolean(before && active && before.contains(active));
  const typing = inside && active.classList.contains("strip-search") ? [active.selectionStart, active.selectionEnd] : null;
  const onBar = inside && active.classList.contains("strip-resizer");
  return (node) => {
    if (typing) {
      const field = node.querySelector(".strip-search");
      field?.focus();
      field?.setSelectionRange?.(typing[0], typing[1]);
    }
    if (onBar) node.querySelector(".strip-resizer")?.focus();
  };
}
