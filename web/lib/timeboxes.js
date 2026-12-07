// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// Timeboxes (ADR 0157): fixed rooms in the day for what a search names.
// Which tasks a box holds is its search, judged here as a perspective's
// is (ADR 0090); whether a closed box hides them is the server's
// `hidden_by`. When the boxes are open comes from samu-core over
// `GET /timeboxes/occurrences`; nothing here unfolds a window.
//
// Here: what a box holds, its occurrences for the calendar, the note when
// a clock starts outside its box, and the settings' section.

import { api, change } from "./api.js";
import { el, uuidv7 } from "./dom.js";
import { COLORS, scopeDot } from "./colors.js";
import { chipField } from "./chipfield.js";
import { matcher, withOrs } from "./query.js";
import { info } from "./message.js";
import { byId, isOpen, state, update } from "./state.js";
import { addDays, today } from "./words.js";
import { locale, tr } from "./i18n.js";

const byPosition = (a, b) => a.position - b.position || a.title.localeCompare(b.title);
// A template repeats on its windows; a block is one room on one day, or
// stands in for one occurrence of a template, moved or skipped (§9).
export const isTemplate = (box) => !box.start && !box.end && !box.replaces;
export const orderedBoxes = () => state.timeboxes.filter(isTemplate).sort(byPosition);
const hasRule = (box) => Boolean(box.chips?.length || box.text?.trim());

// --- What a box holds (§2) ----------------------------------------------------

const tests = new Map();
// Whether a box holds a task: open, and matched by the box's search. A
// box without a search holds nothing.
export function boxHolds(box, status) {
  if (!isOpen(status.task)) return false;
  if (!box.chips?.length && !box.text?.trim()) return false;
  const key = [box.chips, box.text, state.tags, state.folders];
  let made = tests.get(box.id);
  if (!made || made.key.some((k, i) => k !== key[i])) {
    made = { key, test: matcher(withOrs(box.chips ?? []), box.text ?? "") };
    tests.set(box.id, made);
  }
  return made.test(status);
}

// Every task a box holds, those it hides now among them.
export const boxTasks = (box) => [...state.statuses, ...state.hidden].filter((s) => boxHolds(box, s));

// What the strip offers with a box as its source: what its search holds,
// or, for a block without a rule, every task (§9).
export const stripTasks = (box) => (!isTemplate(box) && !hasRule(box) ? [...state.statuses] : boxTasks(box));

// Whether a task dropped into a block fits its rule; one without a rule
// takes everything. The rule only filters: a drop that does not fit is
// written all the same, with a word.
export const fitsRule = (box, status) => !hasRule(box) || boxHolds(box, status);

// --- Occurrences -------------------------------------------------------------

// Asked once per days, again when a box changed. The days are the
// account's; the caller asks a day more on each side when its own zone
// may differ.
let fetched = { key: null, data: null, error: null, for: null };
export function boxOccurrences(from, to) {
  if (!state.timeboxes.length) return { data: [], error: null };
  const key = `${from}|${to}`;
  if (fetched.key === key && fetched.for === state.timeboxes) return fetched;
  fetched = { key, data: fetched.key === key ? fetched.data : null, error: null, for: state.timeboxes };
  const asked = fetched;
  api
    .timeboxOccurrences(from, to)
    .then((data) => {
      asked.data = data;
      if (fetched === asked) update({});
    })
    .catch((error) => {
      asked.error = error.message;
      if (fetched === asked) update({});
    });
  return fetched;
}

const clockText = (date) => date.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" });
const weekdayText = (date) => date.toLocaleDateString(locale(), { weekday: "short" });

// The note when a clock starts on a task whose boxes are all closed
// (§5): when the next of them opens, within a week, in the message line.
// It does not block; a failure to ask says nothing.
export async function noteOnClockIn(taskId) {
  const status = [...state.statuses, ...state.hidden].find((s) => s.task.id === taskId);
  if (!status) return;
  const boxes = state.timeboxes.filter((b) => boxHolds(b, status));
  if (!boxes.length) return;
  let found;
  try {
    found = await api.timeboxOccurrences(addDays(today(), -1), addDays(today(), 7));
  } catch {
    return;
  }
  const now = Date.now();
  const mine = found.filter((o) => boxes.some((b) => b.id === o.timebox));
  if (mine.some((o) => Date.parse(o.start) <= now && now < Date.parse(o.end))) return;
  const next = mine.filter((o) => Date.parse(o.start) > now).sort((a, b) => Date.parse(a.start) - Date.parse(b.start))[0];
  if (!next) return;
  const at = new Date(next.start);
  const sameDay = at.toDateString() === new Date().toDateString();
  const when = sameDay ? clockText(at) : `${weekdayText(at)} ${clockText(at)}`;
  update({ message: info(tr("{box} ist ab {when}", { box: byId(state.timeboxes, next.timebox)?.title ?? "?", when })) });
}

// --- Blocks in the calendar (§9) ----------------------------------------------

// The block being edited in its dialog, by id; drawn by the calendar.
let editing = null;
export const editingBlock = () => (editing ? byId(state.timeboxes, editing) : null);
export function editBlock(id) {
  editing = id;
  update({});
}

// A block of its own from `start` to `end` (Dates), opened to be named.
export async function newBlock(start, end) {
  const id = uuidv7();
  const now = new Date().toISOString();
  await write([
    change.create("timebox", {
      id,
      created: now,
      modified: now,
      title: tr("Block"),
      text: "",
      chips: [],
      position: state.timeboxes.length,
      start: start.toISOString(),
      end: end.toISOString(),
    }),
  ]);
  editBlock(id);
}

// A block that stands in for the occurrence of `template` that starts at
// `replaces` (a Date): moved to `times`, or skipped without them. It takes
// the template's fields as they are now.
function standIn(template, replaces, times) {
  const id = uuidv7();
  const now = new Date().toISOString();
  return change.create("timebox", {
    id,
    created: now,
    modified: now,
    title: template.title,
    color: template.color ?? null,
    text: template.text ?? "",
    chips: template.chips ?? [],
    hide_outside: Boolean(template.hide_outside),
    position: template.position,
    template: template.id,
    replaces: replaces.toISOString(),
    ...(times ? { start: times.start.toISOString(), end: times.end.toISOString() } : {}),
  });
}

// An occurrence (`box`, its `start` as a Date) to other times: a block's
// own fields, or a stand-in for a template's occurrence.
export function moveOccurrence(box, start, times) {
  if (times.end <= times.start) return;
  if (isTemplate(box)) return write([standIn(box, start, times)]);
  return write([change.set(box.id, "start", times.start.toISOString()), change.set(box.id, "end", times.end.toISOString())]);
}

// A template's occurrence left out this once.
export const skipOccurrence = (box, start) => write([standIn(box, start, null)]);

// A block taken away; a stand-in's occurrence is drawn again as its
// template has it.
export function deleteBlock(box) {
  if (editing === box.id) editing = null;
  return write([change.delete(box.id)]);
}

const timeOf = (iso) => {
  const d = new Date(iso);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};
// A time of the block's day as a Date; an end not after the start is on
// the next day, as in a window.
function atTime(iso, hhmmText, after = null) {
  const d = new Date(iso);
  const [h, m] = hhmmText.split(":").map(Number);
  d.setHours(h, m, 0, 0);
  if (after && d <= after) d.setDate(d.getDate() + 1);
  return d;
}

// The dialog of a block: name, colour, rule, times, what the rule holds,
// and delete (or back to the template for a stand-in). Every field is
// written as it changes, as in the settings.
export function blockDialog() {
  const box = editingBlock();
  if (!box) {
    editing = null;
    return null;
  }
  const close = () => {
    editing = null;
    update({});
  };
  const start = box.start ? new Date(box.start) : null;
  const template = box.template ? byId(state.timeboxes, box.template) : null;
  const held = boxTasks(box);
  const hidden = held.filter((s) => s.hidden_by?.includes(box.id)).length;
  const times = start
    ? el("div", { class: "window" }, [
        el("span", { text: start.toLocaleDateString(locale(), { weekday: "short", day: "numeric", month: "short" }) }),
        el("input", {
          type: "time",
          value: timeOf(box.start),
          "aria-label": tr("von"),
          onchange: (e) => {
            if (!e.target.value) return;
            const from = atTime(box.start, e.target.value);
            const length = new Date(box.end) - new Date(box.start);
            moveOccurrence(box, start, { start: from, end: new Date(from.getTime() + length) });
          },
        }),
        el("span", { text: "–" }),
        el("input", {
          type: "time",
          value: timeOf(box.end),
          "aria-label": tr("bis"),
          onchange: (e) => e.target.value && moveOccurrence(box, start, { start, end: atTime(box.start, e.target.value, start) }),
        }),
      ])
    : el("p", { class: "quiet", text: tr("Dieses Vorkommen fällt aus.") });
  const dialog = el("div", { class: "box timebox-block", role: "dialog", "aria-modal": "true", "aria-label": tr("Block") }, [
    el("h2", { text: template ? tr("Block aus „{title}“", { title: template.title }) : tr("Block") }),
    el("div", { class: "scope-edit timebox-edit" }, [
      el("label", { class: "field", text: "Name" }),
      textField(box, "title", "Name"),
      el("label", { class: "field", text: tr("Farbe des Bands im Kalender") }),
      colorPicker(box),
      el("label", { class: "field", text: tr("Zeit") }),
      times,
      el("label", { class: "field", text: tr("Regel: nur Aufgaben dieser Suche (leer: alle)") }),
      chipField(box.id, box.chips ?? [], (chips) => write([change.set(box.id, "chips", chips)]), { or: true }),
      textField(box, "text", tr("Freier Text der Suche"), tr("Freier Text der Suche")),
      hasRule(box) ? preview(box, held, hidden) : null,
    ]),
    el("div", { class: "buttons" }, [
      el("button", {
        type: "button",
        text: template ? tr("Wieder wie die Vorlage") : tr("Block löschen"),
        onclick: () => deleteBlock(box).then(() => update({})),
      }),
      el("button", { type: "button", class: "primary", text: tr("Fertig"), onclick: close }),
    ]),
  ]);
  const overlay = el("div", { class: "overlay", onclick: (event) => event.target === event.currentTarget && close(), onkeydown: (event) => event.key === "Escape" && close() }, [dialog]);
  return overlay;
}

// --- Settings (§6) -------------------------------------------------------------

let chosen = null;
let confirming = null;

async function write(changes) {
  try {
    await api.write(changes);
  } catch (error) {
    update({ message: error.message });
  }
}

async function newBox() {
  const id = uuidv7();
  const now = new Date().toISOString();
  await write([
    change.create("timebox", {
      id,
      created: now,
      modified: now,
      title: tr("Neue Timebox"),
      windows: [{ days: ["mo", "tu", "we", "th", "fr"], from: "17:00:00", to: "19:00:00" }],
      text: "",
      chips: [],
      hide_outside: false,
      position: state.timeboxes.length,
    }),
  ]);
  chosen = id;
  update({});
}

const DAYS = [["mo", tr("Mo")], ["tu", tr("Di")], ["we", tr("Mi")], ["th", tr("Do")], ["fr", tr("Fr")], ["sa", tr("Sa")], ["su", tr("So")]];
const hhmm = (time) => (time ?? "00:00:00").slice(0, 5);

// The windows as a scope's schedule is edited (ADR 0043 §7), written as a
// whole and kept on the object at once, so a second click builds on the
// first.
function windowsEditor(box) {
  const windows = box.windows ?? [];
  const save = (next) => {
    box.windows = next;
    write([change.set(box.id, "windows", next)]);
  };
  const change1 = (i, patch) => save(windows.map((w, j) => (j === i ? { ...w, ...patch } : w)));
  const rows = windows.map((w, i) =>
    el("div", { class: "window" }, [
      el(
        "span",
        { class: "days" },
        DAYS.map(([key, label]) => {
          const on = w.days.includes(key);
          return el("button", {
            type: "button",
            class: `chip day${on ? " on" : ""}`,
            "aria-pressed": on ? "true" : "false",
            text: label,
            onclick: () => {
              const days = on ? w.days.filter((d) => d !== key) : DAYS.map(([k]) => k).filter((k) => k === key || w.days.includes(k));
              if (days.length) change1(i, { days });
            },
          });
        }),
      ),
      el("input", { type: "time", value: hhmm(w.from), "aria-label": tr("von"), onchange: (e) => e.target.value && change1(i, { from: `${e.target.value}:00` }) }),
      el("span", { text: "–" }),
      el("input", { type: "time", value: hhmm(w.to), "aria-label": tr("bis"), onchange: (e) => e.target.value && change1(i, { to: `${e.target.value}:00` }) }),
      el("button", { type: "button", class: "remove", text: "×", "aria-label": tr("Fenster entfernen"), onclick: () => save(windows.filter((_, j) => j !== i)) }),
    ]),
  );
  return el("div", { class: "schedule" }, [
    el("label", { class: "field", text: tr("Zeiten: Wochentage und von–bis in der Zone des Kontos; endet „bis“ nicht nach „von“, endet das Fenster am nächsten Tag") }),
    ...rows,
    el("button", {
      type: "button",
      text: tr("+ Fenster"),
      onclick: () => save([...windows, { days: ["mo", "tu", "we", "th", "fr"], from: "17:00:00", to: "19:00:00" }]),
    }),
  ]);
}

function colorPicker(box) {
  const current = box.color ?? null;
  const swatch = (color, title) =>
    el("button", {
      type: "button",
      role: "radio",
      title,
      "aria-label": title,
      "aria-checked": String(current === color),
      onclick: () => current !== color && write([change.set(box.id, "color", color)]),
    }, scopeDot(color));
  return el("div", { class: "scope-colors", role: "radiogroup", "aria-label": tr("Farbe") }, [swatch(null, tr("Keine Farbe")), ...COLORS.map(([color, title]) => swatch(color, title))]);
}

// Kept across redraws, so a reload from /events does not take the text
// from under the cursor.
const fields = new Map();
function textField(box, name, label, placeholder = null) {
  let field = fields.get(name);
  if (!field || field.box !== box.id) {
    const input = el("input", {
      autocomplete: "off",
      "aria-label": label,
      placeholder,
      onchange: (event) => {
        const value = event.target.value.trim();
        const now = byId(state.timeboxes, box.id);
        if (!now || value === (now[name] ?? "")) return;
        if (name === "title" && !value) return;
        write([change.set(box.id, name, value)]);
      },
      onkeydown: (event) => {
        if (event.key === "Enter") event.target.blur();
      },
    });
    input.value = box[name] ?? "";
    field = { box: box.id, input };
    fields.set(name, field);
  } else if (document.activeElement !== field.input) field.input.value = box[name] ?? "";
  return field.input;
}

// What the search holds now: the count, and the first few titles, so a
// box that holds too much or nothing shows it before it hides anything.
const SHOWN = 5;
function preview(box, held, hidden) {
  const title = held.length
    ? tr("Vorschau: gerade {n} offene Aufgaben in der Box{hidden}", { n: held.length, hidden: hidden ? tr(", davon ausgeblendet: {n}", { n: hidden }) : "" })
    : box.chips?.length || box.text?.trim()
      ? tr("Vorschau: die Suche trifft gerade keine offene Aufgabe.")
      : tr("Vorschau: ohne Suche hält die Box keine Aufgabe.");
  const rows = held.slice(0, SHOWN).map((s) =>
    el("li", {}, [
      el("span", { text: s.task.title }),
      s.hidden_by?.includes(box.id) ? el("span", { class: "quiet", text: ` · ${tr("ausgeblendet")}` }) : null,
    ]),
  );
  if (held.length > SHOWN) rows.push(el("li", { class: "quiet", text: tr("… und {n} weitere", { n: held.length - SHOWN }) }));
  return el("div", { class: "timebox-preview", role: "status" }, [el("strong", { text: title }), rows.length ? el("ul", {}, rows) : null]);
}

function editor(box) {
  if (!box) {
    return el("div", { class: "scope-edit" }, el("p", {
      class: "empty",
      text: tr("Noch keine Timebox. Eine Timebox ist ein fester Raum im Tag für das, was eine Suche nennt: etwa „Vibecoding, werktags 17–19 Uhr“."),
    }));
  }
  const held = boxTasks(box);
  const hidden = held.filter((s) => s.hidden_by?.includes(box.id)).length;
  const deleting = confirming === box.id;
  const boxes = orderedBoxes();
  const at = boxes.findIndex((b) => b.id === box.id);
  // One step up or down: every box gets its place in the new order as
  // its position, written only where it changes.
  const move = (step) => {
    const next = [...boxes];
    [next[at], next[at + step]] = [next[at + step], next[at]];
    write(next.flatMap((b, i) => (b.position === i ? [] : [change.set(b.id, "position", i)])));
  };
  return el("div", { class: "scope-edit timebox-edit" }, [
    el("label", { class: "field", text: "Name" }),
    textField(box, "title", "Name"),
    el("label", { class: "field", text: tr("Farbe des Bands im Kalender") }),
    colorPicker(box),
    windowsEditor(box),
    el("label", { class: "field", text: tr("Was in die Box gehört: eine Suche wie im Suchfeld") }),
    chipField(box.id, box.chips ?? [], (chips) => write([change.set(box.id, "chips", chips)]), { or: true }),
    textField(box, "text", tr("Freier Text der Suche"), tr("Freier Text der Suche")),
    preview(box, held, hidden),
    el("label", { class: "toggle" }, [
      el("input", { type: "checkbox", checked: Boolean(box.hide_outside), onchange: (e) => write([change.set(box.id, "hide_outside", e.target.checked)]) }),
      el("span", {}, [
        tr("Außerhalb ihrer Zeiten ausblenden"),
        el("span", { class: "quiet", text: ` – ${tr("ihre Aufgaben fehlen in den Listen, solange keine ihrer Boxen offen ist; die Suche, der Kalender und die Leiste der Box zeigen sie, Fälliges zählt der Hinweis oben")}` }),
      ]),
    ]),
    el("div", { class: "actions" }, [
      el("span", {}, [
      el("button", { type: "button", text: "↑", "aria-label": tr("nach oben"), disabled: at <= 0, onclick: () => move(-1) }),
      el("button", { type: "button", text: "↓", "aria-label": tr("nach unten"), disabled: at >= boxes.length - 1, onclick: () => move(1) }),
      ]),
      el("button", {
        type: "button",
        class: deleting ? "danger" : null,
        text: deleting ? tr("Wirklich löschen?") : tr("Timebox löschen"),
        onclick: async () => {
          if (!deleting) {
            confirming = box.id;
            update({});
            return;
          }
          confirming = null;
          await write([change.delete(box.id)]);
          chosen = null;
          update({});
        },
      }),
    ]),
  ]);
}

export function timeboxesPane() {
  const boxes = orderedBoxes();
  if (!boxes.some((b) => b.id === chosen)) chosen = boxes[0]?.id ?? null;
  const box = chosen ? byId(state.timeboxes, chosen) : null;
  return el("div", { class: "panes scopes" }, [
    el("div", { class: "scope-list" }, [
      el(
        "ul",
        {},
        boxes.map((b) =>
          el(
            "li",
            { class: chosen === b.id ? "current" : null },
            el("button", {
              type: "button",
              onclick: () => {
                confirming = null;
                chosen = b.id;
                update({});
              },
            }, [el("span", { text: b.title }), b.hide_outside ? el("span", { class: "quiet", text: tr("blendet aus") }) : null]),
          ),
        ),
      ),
      el("button", { type: "button", text: tr("+ Neue Timebox"), onclick: newBox }),
    ]),
    editor(box),
  ]);
}
