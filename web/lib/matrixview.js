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
// Sorting (§7, §8): a row dragged onto a quadrant or the strip, onto a
// zone in a quadrant's head, or sent there by a key. What that writes is
// decided by matrix.js (`sortInto`); here it becomes one write, after the
// small choice of a date where one is wanted.
//
// What a browser remembers per view (§9): the sorting of each quadrant,
// and what strip.js keeps of the strip.

import { change, api, together } from "./api.js";
import { draggedTasks, forgetDrag, pickedStatuses, rowDrag } from "./bulk.js";
import { $, el, replace } from "./dom.js";
import { tr } from "./i18n.js";
import { dayChoices, nextSort, placed, quadrantOf, quadrantOrder, SORTABLE, sortInto, stripOrder, urgentTagOf, zonesOf } from "./matrix.js";
import { byId, isOpen, state, statusOf, tagTitle, update } from "./state.js";
import { keep as stripKeep, keepStrip, keptFor as stripKept, resizer, strip, stripFolded, widthOf } from "./strip.js";
import { shortDay, tagPath, today } from "./words.js";

const FOUR = ["do", "schedule", "delegate", "drop"];

// What to do with a quadrant, beside its heading.
const VERBS = { do: tr("Erledigen"), schedule: tr("Planen"), delegate: tr("Abgeben"), drop: tr("Lassen") };

const COLUMN_NAMES = { priority: tr("Priorität"), due: tr("Fällig"), flag: tr("Markierung"), tag: tr("Dringend-Tag") };
const COLUMN_HEADS = { priority: "!", due: tr("Fällig"), flag: "⚑", tag: "Tag" };

// --- What the browser keeps ----------------------------------------------

const STORE = "samu.matrix";
const keptFor = (key) => stripKept(STORE, key);
const keep = (key, patch) => stripKeep(STORE, key, patch);

// --- Sorting into a quadrant (§7, §8) -------------------------------------

// The matrix on screen, for the keys.
let last = null;

// A drop that waits for its date: { key, rule, target, kind, plans }.
let asking = null;

const toChange = (id) => (op) =>
  op.addTag ? change.addTag(id, op.addTag) : op.removeTag ? change.removeTag(id, op.removeTag) : change.set(id, op.set, op.value);

// Writes the plans, all in one write. `day` is the date for those that
// asked for one, null for none. The reload is waited for, because only
// the server knows whether a date makes a task urgent (its warning
// period): what did not arrive where it was sent is said.
async function send({ rule, target, plans }, day = null) {
  const changes = plans.flatMap((p) => [
    ...p.ops.map(toChange(p.id)),
    ...(p.ask ? [change.set(p.id, "due", day ? { date: day } : null)] : []),
  ]);
  if (!changes.length) return;
  try {
    await together(() => api.write(changes));
  } catch (error) {
    update({ message: error.message });
    return;
  }
  const dated = plans.filter((p) => p.ask).map((p) => statusOf(p.id)).filter(Boolean);
  const n = dated.filter((s) => quadrantOf(rule, s) !== target).length;
  if (n) update({ message: tr("Nicht im gewählten Quadranten: {n}. Ob ein Datum dringend macht, entscheidet die Warnfrist.", { n }) });
}

// Sends the open tasks `ids` to `target` (a quadrant or "unsorted"),
// through `zone` of its head or plainly.
function sortTasks(key, rule, ids, target, zone = null) {
  const plans = ids
    .map(statusOf)
    .filter((s) => s && isOpen(s.task))
    .map((s) => ({ id: s.task.id, ...sortInto(rule, s, target, zone) }));
  const kind = plans.find((p) => p.ask)?.ask ?? null;
  const drop = { key, rule, target, kind, plans };
  if (!kind) {
    send(drop);
    return;
  }
  asking = { ...drop, fresh: true };
  update({ message: null });
}

// `1` to `4` and `0` (§7): the picked tasks, or the selected one, to a
// quadrant or the strip. False where no matrix is shown.
export function sortSelected(target) {
  if (!last || !document.querySelector("#list > .matrix")) return false;
  const ids = state.picked.size ? pickedStatuses().map((s) => s.task.id) : state.selected ? [state.selected] : [];
  if (ids.length) sortTasks(last.key, last.rule, ids, target);
  return true;
}

function answer(day) {
  const drop = asking;
  asking = null;
  update({});
  if (drop) send(drop, day);
}

// Cancelling leaves every task where it was.
function cancelAsk() {
  asking = null;
  update({});
}

const DAY_NAMES = {
  today: tr("heute"),
  tomorrow: tr("morgen"),
  week: tr("diese Woche"),
  "next-week": tr("nächste Woche"),
  month: tr("in einem Monat"),
};

// The small choice of a date, in the head of the quadrant asked about.
function askBar() {
  const n = asking.plans.filter((p) => p.ask).length;
  const text = asking.kind === "due" ? tr("Fällig ({n}):", { n }) : tr("Neues Datum ({n}):", { n });
  const choice = (k, label, day) => el("button", { type: "button", "data-k": k, text: label, title: day ? shortDay({ date: day }) : null, onclick: () => answer(day) });
  return el(
    "div",
    {
      class: "q-ask",
      role: "group",
      "aria-label": text,
      // The keys of the page are not meant here.
      onkeydown: (event) => {
        event.stopPropagation();
        if (event.key !== "Escape") return;
        event.preventDefault();
        cancelAsk();
      },
    },
    [
      el("span", { class: "q-ask-text", text }),
      ...dayChoices(asking.kind, today()).map(([name, day]) => choice(name, DAY_NAMES[name], day)),
      el("input", {
        type: "date",
        "data-k": "date",
        "aria-label": tr("Datum …"),
        title: tr("Datum …"),
        onchange: (event) => event.target.value && answer(event.target.value),
      }),
      asking.kind === "later" ? choice("none", tr("ohne Datum"), null) : null,
      el("button", { type: "button", "data-k": "cancel", class: "link", text: tr("Abbrechen"), onclick: cancelAsk }),
    ],
  );
}

// While a row is dragged the matrix shows its zones. The class is set a
// moment later: a layout that changes in `dragstart` ends the drag.
function undrag() {
  for (const node of document.querySelectorAll(".matrix.dragging")) node.classList.remove("dragging");
  for (const node of document.querySelectorAll(".matrix .drop-into")) node.classList.remove("drop-into");
}

function drag(id) {
  const row = rowDrag(id);
  return {
    draggable: row.draggable,
    ondragstart: (event) => {
      row.ondragstart(event);
      const matrix = event.currentTarget.closest(".matrix");
      setTimeout(() => draggedTasks() && matrix?.classList.add("dragging"));
    },
    ondragend: (event) => {
      row.ondragend(event);
      undrag();
    },
  };
}

// A quadrant, the strip or a zone as the target of a drop.
function dropOn(ctx, target, zone = null) {
  return {
    ondragover: (event) => {
      if (!draggedTasks()) return;
      event.preventDefault();
      event.stopPropagation();
      event.dataTransfer.dropEffect = "move";
      // A zone lies in its quadrant: only the innermost is marked.
      for (const node of document.querySelectorAll(".matrix .drop-into")) if (node !== event.currentTarget) node.classList.remove("drop-into");
      event.currentTarget.classList.add("drop-into");
    },
    ondragleave: (event) => {
      if (!event.currentTarget.contains(event.relatedTarget)) event.currentTarget.classList.remove("drop-into");
    },
    ondrop: (event) => {
      const ids = draggedTasks();
      undrag();
      if (!ids) return;
      event.preventDefault();
      event.stopPropagation();
      forgetDrag();
      sortTasks(ctx.key, ctx.rule, ids, target, zone);
    },
  };
}

const ZONE_NAMES = { due: tr("fällig …"), tag: "Tag", later: tr("Datum ändern …"), untag: tr("Tag weg") };
const ZONE_TITLES = {
  A: tr("Priorität A"),
  B: tr("Priorität B"),
  C: tr("Priorität C"),
  due: tr("Dringend durch ein Fälligkeitsdatum"),
  tag: tr("Dringend durch das Dringend-Tag"),
  later: tr("Ein neues Fälligkeitsdatum"),
  untag: tr("Nur das Dringend-Tag entfernen"),
};

// The zones in the head of a quadrant (§8); shown only while a row is
// dragged.
const zones = (ctx, name) =>
  el(
    "div",
    { class: "q-zones", "aria-hidden": "true" },
    zonesOf(ctx.rule, name).map((zone) => el("span", { class: "q-zone", "data-zone": zone, text: ZONE_NAMES[zone] ?? zone, title: ZONE_TITLES[zone], ...dropOn(ctx, name, zone) })),
  );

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
  return el("tr", { class: rowClasses(status, "trow"), "data-id": task.id, onclick: (event) => ctx.rowClick(event, task.id), ...drag(task.id) }, [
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
  return el("li", { class: rowClasses(status, "row"), "data-id": task.id, onclick: (event) => ctx.rowClick(event, task.id), ...drag(task.id) }, [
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
  return el("section", { class: `quadrant q-${name}`, "data-quadrant": name, "aria-label": ctx.titles[name], ...dropOn(ctx, name) }, [
    el("div", { class: "q-head" }, [
      el("h3", { text: ctx.titles[name] }),
      el("span", { class: "q-verb", text: VERBS[name] }),
      el("span", { class: "count", text: String(rows.length) }),
      zones(ctx, name),
    ]),
    asking?.target === name ? askBar() : null,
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

const stripOf = (ctx, statuses) =>
  strip(
    {
      store: STORE,
      key: ctx.key,
      title: ctx.titles.unsorted,
      cls: "matrix-strip",
      attrs: { "data-quadrant": "unsorted" },
      order: stripOrder(ctx.rule),
      row: (s) => stripRow(ctx, s),
      drop: dropOn(ctx, "unsorted"),
      empty: tr("Nichts einzuordnen."),
    },
    statuses,
  );

// --- The whole ------------------------------------------------------------

function matrixView(ctx) {
  const at = placed(ctx.rule, ctx.statuses);
  const folded = stripFolded(STORE, ctx.key);
  let node = null;
  // Drawn in the order j/k walk: the quadrants, then the strip.
  const quadrants = FOUR.map((name) => quadrant(ctx, name, at[name]));
  const side = stripOf(ctx, at.unsorted);
  node = el("div", { class: `matrix${folded ? " strip-folded" : ""}${draggedTasks() ? " dragging" : ""}`, "data-view-key": ctx.key, style: `--strip: ${widthOf(STORE, ctx.key)}px` }, [
    side,
    folded ? null : resizer(STORE, ctx.key, () => node),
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
  last = { key: ctx.key, rule: ctx.rule };
  // A question belongs to the view it was asked in.
  if (asking && asking.key !== ctx.key) asking = null;
  const scrolls = new Map();
  if (same) for (const box of before.querySelectorAll("[data-scroll]")) scrolls.set(box.dataset.scroll, box.scrollTop);
  const active = document.activeElement;
  const restoreStrip = keepStrip(same ? before : null);
  const inAsk = same && active?.closest?.(".q-ask") ? active.dataset.k : null;
  replace(node, matrixView(ctx));
  for (const box of node.querySelectorAll("[data-scroll]")) {
    const top = scrolls.get(box.dataset.scroll);
    if (top) box.scrollTop = top;
  }
  restoreStrip(node);
  // The choice of a date takes the focus when it opens and keeps it.
  if (asking?.fresh || inAsk) {
    if (asking) asking.fresh = false;
    (node.querySelector(`.q-ask [data-k="${inAsk ?? ""}"]`) ?? node.querySelector(".q-ask button"))?.focus();
  }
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
