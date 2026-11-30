// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The Eisenhower matrix as a display (ADR 0149 §5, §6): two by two,
// important above and urgent on the left, each quadrant a small table that
// sorts by a click on a column head; left of it the strip of what has no
// priority yet, with a search of its own. Where a task stands is computed
// by matrix.js, never stored.
//
// list.js hands in what it has (`drawMatrix(node, ctx)`):
//   key        the view, as the arrangement names it
//   rule       ruleOf(...) for this view
//   statuses   the open tasks of the view, through its filter
//   titles     the headings of the quadrants
//   lead(status), lines(task), rowClick(event, id)
//   working(status)   in a state that is not the first of its workflow
//   visit(id)  a row drawn, for j/k
//
// What a browser remembers per view (§9): the sorting of each quadrant,
// the strip folded and its width. Its search lasts as long as the page.

import { change, api } from "./api.js";
import { $, el, replace } from "./dom.js";
import { tr } from "./i18n.js";
import { nextSort, placed, quadrantOrder, SORTABLE, stripOrder, urgentTagOf } from "./matrix.js";
import { matcher, searchFrom } from "./query.js";
import { byId, state, tagTitle, update } from "./state.js";
import { shortDay, tagPath } from "./words.js";

const FOUR = ["do", "schedule", "delegate", "drop"];

// What to do with a quadrant, beside its heading.
const VERBS = { do: tr("Erledigen"), schedule: tr("Planen"), delegate: tr("Abgeben"), drop: tr("Lassen") };

const COLUMN_NAMES = { priority: tr("Priorität"), due: tr("Fällig"), flag: tr("Markierung"), tag: tr("Dringend-Tag") };
const COLUMN_HEADS = { priority: "!", due: tr("Fällig"), flag: "⚑", tag: "Tag" };

// --- What the browser keeps ----------------------------------------------

const STORE = "samu.matrix";
const MIN_WIDTH = 180;
const MAX_WIDTH = 640;
const DEFAULT_WIDTH = 280;
const PAGE = 50;

let kept = null;
function keptFor(key) {
  if (!kept) {
    try {
      kept = JSON.parse(localStorage.getItem(STORE)) ?? {};
    } catch {
      kept = {};
    }
  }
  return kept[key] ?? {};
}

function keep(key, patch) {
  kept = { ...kept, [key]: { ...keptFor(key), ...patch } };
  try {
    localStorage.setItem(STORE, JSON.stringify(kept));
  } catch {
    // Private mode: it lasts as long as the page.
  }
  update({});
}

// The search of the strip and how many rows it shows, per view.
const searches = new Map();
const pages = new Map();
// On a narrow screen the strip lies folded above the matrix (§6) until it
// is opened; nothing keeps that.
const openedNarrow = new Set();
const narrow = () => globalThis.matchMedia?.("(max-width: 800px)").matches ?? false;

const stripFolded = (key) => (narrow() ? !openedNarrow.has(key) : Boolean(keptFor(key).folded));

function toggleStrip(key) {
  if (narrow()) {
    if (!openedNarrow.delete(key)) openedNarrow.add(key);
    update({});
  } else keep(key, { folded: !keptFor(key).folded });
}

const widthOf = (key) => Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, Number(keptFor(key).width) || DEFAULT_WIDTH));

// --- Rows -----------------------------------------------------------------

const rowClasses = (status, base) =>
  [base, state.selected === status.task.id ? "selected" : null, state.picked.has(status.task.id) ? "picked" : null, status.available ? null : "dim"]
    .filter(Boolean)
    .join(" ");

const stateChip = (status) => (status.state ? el("span", { class: "state", text: tagTitle(status.state) }) : null);

function dueCell(status) {
  const due = status.task.due;
  if (!due) return "";
  const kind = status.due === "overdue" ? "badge due-overdue" : status.due === "soon" ? "badge due-soon" : null;
  return el("span", { class: kind, text: shortDay(due) });
}

function tagCell(ctx, task) {
  const tag = byId(state.tags, urgentTagOf(ctx.rule, task));
  return tag ? el("span", { class: "chip-tag", text: `@${tag.title}`, title: `@${tagPath(tag)}` }) : "";
}

function quadrantRow(ctx, status) {
  const task = status.task;
  ctx.visit(task.id);
  return el("tr", { class: rowClasses(status, "trow"), "data-id": task.id, onclick: (event) => ctx.rowClick(event, task.id) }, [
    el("td", { class: "title-cell" }, el("span", { class: "lead" }, [...ctx.lead(status), el("span", { class: "q-text" }, [ctx.lines(task), stateChip(status)])])),
    el("td", { class: "q-priority" }, task.priority ? el("span", { class: `prio prio-${task.priority}`, text: task.priority }) : ""),
    el("td", { class: "q-due" }, dueCell(status)),
    el("td", { class: "q-flag" }, task.flagged ? el("span", { class: "flag", text: "⚑", title: tr("Markierung"), "aria-label": tr("Markierung") }) : ""),
    el("td", { class: "q-tag" }, tagCell(ctx, task)),
  ]);
}

function stripRow(ctx, status) {
  const task = status.task;
  ctx.visit(task.id);
  return el("li", { class: rowClasses(status, "row"), "data-id": task.id, onclick: (event) => ctx.rowClick(event, task.id) }, [
    ...ctx.lead(status),
    ctx.lines(task),
    el("span", { class: "meta" }, [
      stateChip(status),
      dueCell(status) || null,
      task.flagged ? el("span", { class: "flag", text: "⚑", title: tr("Markierung"), "aria-label": tr("Markierung") }) : null,
      tagCell(ctx, task) || null,
    ]),
  ]);
}

// --- A quadrant (§5) ------------------------------------------------------

function quadrant(ctx, name, statuses) {
  const sort = keptFor(ctx.key).sort?.[name] ?? null;
  const rows = [...statuses].sort(quadrantOrder(ctx.rule, sort, { working: ctx.working, tagName: tagTitle }));
  const head = (column) => {
    const on = sort?.by === column;
    const label = on ? `${COLUMN_HEADS[column]} ${sort.desc ? "↓" : "↑"}` : COLUMN_HEADS[column];
    return el(
      "th",
      { class: `q-${column}${on ? " sorted" : ""}`, "aria-sort": on ? (sort.desc ? "descending" : "ascending") : null },
      el("button", {
        type: "button",
        class: "sort",
        text: label,
        title: COLUMN_NAMES[column],
        "aria-label": COLUMN_NAMES[column],
        onclick: () => keep(ctx.key, { sort: { ...keptFor(ctx.key).sort, [name]: nextSort(sort, column) } }),
      }),
    );
  };
  return el("section", { class: `quadrant q-${name}`, "data-quadrant": name, "aria-label": ctx.titles[name] }, [
    el("div", { class: "q-head" }, [
      el("h3", { text: ctx.titles[name] }),
      el("span", { class: "q-verb", text: VERBS[name] }),
      el("span", { class: "count", text: String(rows.length) }),
    ]),
    el(
      "div",
      { class: "q-scroll", "data-scroll": name },
      rows.length
        ? el("table", { class: "task-table q-table" }, [
            el("thead", {}, el("tr", {}, [el("th", { text: tr("Aufgabe") }), ...SORTABLE.map(head)])),
            el("tbody", {}, rows.map((s) => quadrantRow(ctx, s))),
          ])
        : el("p", { class: "empty", text: tr("Nichts hier.") }),
    ),
  ]);
}

// --- The strip "not sorted" (§6) ------------------------------------------

function strip(ctx, statuses) {
  const key = ctx.key;
  const folded = stripFolded(key);
  const fold = el("button", {
    type: "button",
    class: "fold",
    "aria-label": folded ? tr("aufklappen") : tr("zuklappen"),
    "aria-expanded": String(!folded),
    text: folded ? "▸" : "▾",
    onclick: () => toggleStrip(key),
  });
  const head = el("div", { class: "strip-head" }, [
    fold,
    el("h3", { text: ctx.titles.unsorted, onclick: () => toggleStrip(key) }),
    el("span", { class: "count", text: String(statuses.length) }),
  ]);
  if (folded) return el("aside", { class: "matrix-strip folded", "data-quadrant": "unsorted", "aria-label": ctx.titles.unsorted }, [head]);

  const line = searches.get(key) ?? "";
  const { searchChips, search } = searchFrom(line);
  const fits = matcher(searchChips, search);
  const hits = (line.trim() ? statuses.filter(fits) : [...statuses]).sort(stripOrder(ctx.rule));
  const limit = pages.get(key) ?? PAGE;
  const drawn = hits.slice(0, limit);
  const rest = hits.length - drawn.length;
  const more = () => {
    pages.set(key, limit + PAGE);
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
      searches.set(key, event.target.value);
      pages.delete(key);
      update({});
    },
    // The keys of the page are not meant while typing here.
    onkeydown: (event) => {
      event.stopPropagation();
      if (event.key === "Escape" && event.target.value) {
        searches.delete(key);
        pages.delete(key);
        update({});
      } else if (event.key === "Escape") event.target.blur();
    },
  });
  return el("aside", { class: "matrix-strip", "data-quadrant": "unsorted", "aria-label": ctx.titles.unsorted }, [
    head,
    field,
    el(
      "div",
      {
        class: "strip-scroll",
        "data-scroll": "unsorted",
        // Most tasks have no priority: more of them as it scrolls.
        onscroll: (event) => {
          const box = event.currentTarget;
          if (rest > 0 && box.scrollTop + box.clientHeight >= box.scrollHeight - 80) more();
        },
      },
      [
        drawn.length
          ? el("ul", { class: "rows" }, drawn.map((s) => stripRow(ctx, s)))
          : el("p", { class: "empty", text: line.trim() ? tr("Kein Treffer.") : tr("Nichts einzuordnen.") }),
        rest > 0 ? el("button", { type: "button", class: "link strip-more", text: tr("Mehr ({rest})", { rest }), onclick: more }) : null,
      ],
    ),
  ]);
}

// The bar between strip and matrix: dragging it sets the strip's width,
// a double click the default, ← → by the keyboard.
function resizer(key, root) {
  const set = (width) => keep(key, { width: Math.round(Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, width))) });
  return el("div", {
    class: "resizer matrix-resizer",
    role: "separator",
    "aria-orientation": "vertical",
    "aria-label": tr("Breite des Streifens"),
    title: tr("Ziehen: Breite des Streifens; Doppelklick: zurücksetzen"),
    tabindex: "0",
    ondblclick: () => keep(key, { width: DEFAULT_WIDTH }),
    onkeydown: (event) => {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      event.preventDefault();
      event.stopPropagation();
      set(widthOf(key) + (event.key === "ArrowLeft" ? -20 : 20));
    },
    onpointerdown: (event) => {
      event.preventDefault();
      const bar = event.currentTarget;
      const from = event.clientX;
      const start = widthOf(key);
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

// --- The whole ------------------------------------------------------------

function matrixView(ctx) {
  const at = placed(ctx.rule, ctx.statuses);
  const folded = stripFolded(ctx.key);
  let node = null;
  // Drawn in the order j/k walk: the quadrants, then the strip.
  const quadrants = FOUR.map((name) => quadrant(ctx, name, at[name]));
  const side = strip(ctx, at.unsorted);
  node = el("div", { class: `matrix${folded ? " strip-folded" : ""}`, "data-view-key": ctx.key, style: `--strip: ${widthOf(ctx.key)}px` }, [
    side,
    folded ? null : resizer(ctx.key, () => node),
    el("div", { class: "matrix-grid" }, [
      el("span", { class: "axis axis-urgent", text: tr("dringend") }),
      el("span", { class: "axis axis-calm", text: tr("nicht dringend") }),
      el("span", { class: "axis axis-important", text: tr("wichtig") }),
      el("span", { class: "axis axis-minor", text: tr("nicht wichtig") }),
      ...quadrants,
    ]),
  ]);
  return node;
}

// Draws the matrix into `node`. The quadrants and the strip scroll on
// their own, so where each stood is put back, and the strip's search
// keeps its focus and caret.
export function drawMatrix(node, ctx) {
  const before = node.querySelector(":scope > .matrix");
  const same = before?.dataset.viewKey === ctx.key;
  const scrolls = new Map();
  if (same) for (const box of before.querySelectorAll("[data-scroll]")) scrolls.set(box.dataset.scroll, box.scrollTop);
  const active = document.activeElement;
  const typing = same && active?.classList?.contains("strip-search") ? [active.selectionStart, active.selectionEnd] : null;
  const onBar = same && active?.classList?.contains("matrix-resizer");
  replace(node, matrixView(ctx));
  for (const box of node.querySelectorAll("[data-scroll]")) {
    const top = scrolls.get(box.dataset.scroll);
    if (top) box.scrollTop = top;
  }
  if (typing) {
    const field = node.querySelector(".strip-search");
    field?.focus();
    field?.setSelectionRange?.(typing[0], typing[1]);
  }
  if (onBar) node.querySelector(".matrix-resizer")?.focus();
}

// --- The button "Regel" and its menu (§9) ---------------------------------

let menuOpen = false;

export const matrixMenuOpen = () => menuOpen;

export function toggleMatrixMenu() {
  menuOpen = !menuOpen;
  update({});
}

export function closeMatrixMenu() {
  if (menuOpen) toggleMatrixMenu();
}

// A perspective's own rule, each part of it or the account's (§9); null
// when it holds nothing of its own.
function ownRule(own, patch) {
  const next = { ...own, ...patch };
  for (const field of Object.keys(next)) if (next[field] === null || next[field] === undefined) delete next[field];
  return Object.keys(next).length ? next : null;
}

// `shown`: the middle is a matrix. `p` is the perspective on screen or
// null; another view has the account's rule, which the settings change.
export function renderMatrixMenu(shown, p) {
  const button = $("matrix-rule");
  const box = $("matrix-menu");
  button.hidden = !shown;
  const open = shown && menuOpen && Boolean(p);
  button.setAttribute("aria-expanded", String(open));
  box.hidden = !open;
  if (!open) {
    replace(box);
    return;
  }
  const own = p.matrix ?? {};
  const account = state.accountSettings ?? {};
  const set = (patch) => {
    const value = ownRule(own, patch);
    p.matrix = value;
    update({});
    api.write([change.set(p.id, "matrix", value)]).catch((error) => update({ message: error.message }));
  };
  const option = (value, text, selected) => el("option", { value, text, selected: selected || null });
  const tags = state.tags.filter((t) => t.status !== "dropped").sort((a, b) => tagPath(a).localeCompare(tagPath(b), "de"));
  const accountTag = byId(state.tags, account.matrix_urgent_tag);
  const asAccount = (what) => tr("wie im Konto ({what})", { what });
  replace(box, [
    el("label", {}, [
      `${tr("Wichtig ab")} `,
      el("select", { "data-k": "important", onchange: (event) => set({ important: event.target.value || null }) }, [
        option("", asAccount(account.matrix_important === "A" ? tr("nur A") : tr("A oder B")), !own.important),
        option("B", tr("A oder B"), own.important === "B"),
        option("A", tr("nur A"), own.important === "A"),
      ]),
    ]),
    el("label", {}, [
      `${tr("Dringend-Tag")} `,
      el("select", { "data-k": "urgent_tag", onchange: (event) => set({ urgent_tag: event.target.value || null }) }, [
        option("", asAccount(accountTag ? `@${tagPath(accountTag)}` : tr("keines")), !own.urgent_tag),
        ...tags.map((t) => option(t.id, `@${tagPath(t)}`, own.urgent_tag === t.id)),
      ]),
    ]),
    el("label", {}, [
      `${tr("Markierung")} `,
      el(
        "select",
        { "data-k": "flag", onchange: (event) => set({ flag: event.target.value === "" ? null : event.target.value === "on" }) },
        [
          option("", asAccount(account.matrix_flag ? tr("zählt als dringend") : tr("zählt nicht")), own.flag === undefined || own.flag === null),
          option("on", tr("zählt als dringend"), own.flag === true),
          option("off", tr("zählt nicht"), own.flag === false),
        ],
      ),
    ]),
    el("button", { type: "button", text: tr("Fertig"), onclick: closeMatrixMenu }),
  ]);
}
