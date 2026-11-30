// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The quadrants of web/lib/matrix.js against the cases samu-core meets as
// well (ADR 0149 §4): testdata/matrix/cases.json. Run by `make check` with
// node, no packages.

import { readFileSync } from "node:fs";

const root = new URL("../../", import.meta.url);
const { QUADRANTS, dayChoices, nextSort, placed, quadrantOf, quadrantOrder, ruleOf, sortInto, stripOrder, tagTree, urgent, urgentTagOf, zonesOf } = await import(new URL("web/lib/matrix.js", root));
const doc = JSON.parse(readFileSync(new URL("testdata/matrix/cases.json", root), "utf8"));

let failed = 0;
const check = (what, got, want) => {
  if (JSON.stringify(got) !== JSON.stringify(want)) {
    failed += 1;
    console.error(`${what}\n  got  ${JSON.stringify(got)}\n  want ${JSON.stringify(want)}`);
  }
};

if (doc.cases.length < 5 || doc.tasks.length < 10) {
  console.error(`only ${doc.cases.length} cases of ${doc.tasks.length} tasks: the file is not what it should be`);
  process.exit(1);
}
const seen = new Set();
let leftOut = 0;
for (const c of doc.cases) {
  const rule = ruleOf(c.settings, c.own, doc.tags);
  check(`${c.about}: every task is placed`, Object.keys(c.placed).length, doc.tasks.length);
  for (const status of doc.tasks) {
    const want = c.placed[status.task.id];
    const got = quadrantOf(rule, status);
    check(`${c.about}: ${status.task.title}`, got, want?.quadrant ?? null);
    if (got === null) leftOut += 1;
    else {
      seen.add(got);
      check(`${c.about}: ${status.task.title} urgent`, urgent(rule, status), want?.urgent);
    }
  }
}
// A file that names one quadrant only would hold nothing.
check("every quadrant is met", [...seen].sort(), [...QUADRANTS].sort());
if (!leftOut) {
  failed += 1;
  console.error("no closed task among the cases");
}

// Without settings at all (an older server) the defaults hold.
check("no settings", ruleOf(undefined, null, []), { important: "B", urgentTag: null, urgentTags: new Set(), flag: false });
check("a perspective's own flag off beats the account's", ruleOf({ matrix_flag: true }, { flag: false }, []).flag, false);

// The tree of a tag ends at a cycle.
const tags = [
  { id: "1", parent: "3" },
  { id: "2", parent: "1" },
  { id: "3", parent: "2" },
  { id: "4" },
];
check("tagTree", [...tagTree("1", tags)].sort(), ["1", "2", "3"]);

// --- The display (§5, §6): what stands where, and in which order ---------

const rule = ruleOf({ matrix_important: "B", matrix_urgent_tag: "u" }, null, [{ id: "u" }, { id: "u1", parent: "u" }, { id: "x" }]);
const task = (id, fields = {}, due = null) => ({ due, task: { id, title: id, tags: [], ...fields } });
const shown = [
  task("a-late", { priority: "A", due: { date: "2026-03-09" } }, "overdue"),
  task("b-tagged", { priority: "B", tags: [{ tag: "x" }, { tag: "u1" }] }),
  task("b-plain", { priority: "B", due: { date: "2026-05-01" } }),
  task("a-plain", { priority: "A", flagged: true }),
  task("c-soon", { priority: "C", due: { date: "2026-03-11" } }, "soon"),
  task("c-plain", { priority: "C" }),
  task("none-old", { created: "2026-01-01T00:00:00Z" }),
  task("none-new", { created: "2026-03-01T00:00:00Z" }),
  task("none-urgent", { created: "2025-01-01T00:00:00Z", tags: [{ tag: "u" }] }),
  task("done", { priority: "A", completed_at: "2026-03-01T00:00:00Z" }),
];
const ids = (list) => list.map((s) => s.task.id);
const at = placed(rule, shown);
check("placed: do", ids(at.do), ["a-late", "b-tagged"]);
check("placed: schedule", ids(at.schedule), ["b-plain", "a-plain"]);
check("placed: delegate", ids(at.delegate), ["c-soon"]);
check("placed: drop", ids(at.drop), ["c-plain"]);
check("placed: unsorted", ids(at.unsorted), ["none-old", "none-new", "none-urgent"]);
check("placed: every open task once", Object.values(at).flat().length, shown.length - 1);

check("urgentTagOf: the one below the urgent tag", urgentTagOf(rule, shown[1].task), "u1");
check("urgentTagOf: none", urgentTagOf(rule, shown[2].task), null);

const open = shown.slice(0, 6);
const sorted = (sort, extra) => ids([...open].sort(quadrantOrder(rule, sort, extra)));
check("order: priority, due, title without a sorting", sorted(null), ["a-late", "a-plain", "b-plain", "b-tagged", "c-soon", "c-plain"]);
check(
  "order: what is being worked on first",
  sorted(null, { working: (s) => s.task.id === "c-plain" || s.task.id === "b-tagged" }),
  ["b-tagged", "c-plain", "a-late", "a-plain", "b-plain", "c-soon"],
);
check("order: due upward, none last", sorted({ by: "due", desc: false }), ["a-late", "c-soon", "b-plain", "a-plain", "b-tagged", "c-plain"]);
check("order: due downward, none still last", sorted({ by: "due", desc: true }), ["b-plain", "c-soon", "a-late", "a-plain", "b-tagged", "c-plain"]);
check("order: priority downward", sorted({ by: "priority", desc: true }).slice(0, 2), ["c-soon", "c-plain"]);
check("order: flagged first", sorted({ by: "flag", desc: false })[0], "a-plain");
check("order: the urgent tag by its name", sorted({ by: "tag", desc: false }, { tagName: () => "today" })[0], "b-tagged");
check("order: an unknown column sorts nothing", sorted({ by: "nonsense", desc: true }), sorted(null));

check("strip: urgent first, then the newest", ids([...at.unsorted].sort(stripOrder(rule))), ["none-urgent", "none-new", "none-old"]);

check("nextSort: upward", nextSort(null, "due"), { by: "due", desc: false });
check("nextSort: then downward", nextSort({ by: "due", desc: false }, "due"), { by: "due", desc: true });
check("nextSort: then none", nextSort({ by: "due", desc: true }, "due"), null);
check("nextSort: another column starts upward", nextSort({ by: "due", desc: true }, "flag"), { by: "flag", desc: false });

// --- Sorting into a quadrant (§7, §8) -------------------------------------

// The status after its writes, as the server would answer: a date asked
// for is set, and `due` says whether that date makes the task urgent.
function after(status, { ops, ask }, dated = null) {
  const t = { ...status.task, tags: [...(status.task.tags ?? [])] };
  let due = status.due;
  for (const op of ops) {
    if (op.set) t[op.set] = op.value;
    else if (op.addTag) t.tags.push({ tag: op.addTag });
    else if (op.removeTag) t.tags = t.tags.filter((x) => x.tag !== op.removeTag);
  }
  if (ask) {
    t.due = { date: "2026-06-01" };
    due = dated;
  }
  return { due, task: t };
}
const lands = (what, r, status, target, zone = null) => {
  const plan = sortInto(r, status, target, zone);
  check(`${what}: lands in ${target}`, quadrantOf(r, after(status, plan, plan.ask === "due" ? "soon" : null)), target);
  return plan;
};
const tagged = rule;
const flagRule = ruleOf({ matrix_flag: true }, null, []);
const bare = ruleOf({}, null, []);
const strict = ruleOf({ matrix_important: "A", matrix_urgent_tag: "u" }, null, [{ id: "u" }]);
const none = task("n");
const late = task("late", { priority: "C", due: { date: "2026-03-09" } }, "overdue");

check("upper row: A for what has no priority", lands("none → schedule", tagged, none, "schedule"), { ops: [{ set: "priority", value: "A" }], ask: null });
check("upper row: what is important keeps its B", lands("B → schedule", tagged, task("b", { priority: "B" }), "schedule"), { ops: [], ask: null });
check("upper row: B is not important above the threshold A", lands("B → schedule, strict", strict, task("b", { priority: "B" }), "schedule").ops, [{ set: "priority", value: "A" }]);
check("lower row: C", lands("A → drop", tagged, task("a", { priority: "A" }), "drop"), { ops: [{ set: "priority", value: "C" }], ask: null });
check("lower row: B becomes C as well", lands("B → drop", strict, task("b", { priority: "B" }), "drop").ops, [{ set: "priority", value: "C" }]);
check("urgent: the named tag", lands("none → do", tagged, none, "do"), { ops: [{ set: "priority", value: "A" }, { addTag: "u" }], ask: null });
check("urgent: nothing for what is urgent by its date", lands("late → do", tagged, late, "do"), { ops: [{ set: "priority", value: "A" }], ask: null });
check("urgent: nothing for a tag below the urgent one", lands("below → delegate", tagged, task("x", { priority: "C", tags: [{ tag: "u1" }] }), "delegate"), { ops: [], ask: null });
check("urgent: the flag without a tag", lands("none → delegate, flag", flagRule, none, "delegate"), { ops: [{ set: "priority", value: "C" }, { set: "flagged", value: true }], ask: null });
check("urgent: a date without tag and flag", lands("none → do, bare", bare, none, "do"), { ops: [{ set: "priority", value: "A" }], ask: "due" });
check(
  "calm: the urgent tag and the one below go, another stays",
  lands("tags → schedule", tagged, task("t", { priority: "A", tags: [{ tag: "x" }, { tag: "u1" }, { tag: "u" }] }), "schedule"),
  { ops: [{ removeTag: "u1" }, { removeTag: "u" }], ask: null },
);
check("calm: the flag goes where it counts", lands("flag → drop", flagRule, task("f", { priority: "C", flagged: true }), "drop"), { ops: [{ set: "flagged", value: false }], ask: null });
check("calm: the flag stays where it does not count", lands("flag → drop, tagged", tagged, task("f", { priority: "C", flagged: true }), "drop"), { ops: [], ask: null });
check("calm: urgent by its date asks for a new one", lands("late → drop", tagged, late, "drop"), { ops: [], ask: "later" });
check("strip: the priority goes, the tag stays", lands("→ strip", tagged, task("s", { priority: "A", tags: [{ tag: "u" }] }), "unsorted"), { ops: [{ set: "priority", value: null }], ask: null });
check("strip: nothing for what is there", sortInto(tagged, none, "unsorted"), { ops: [], ask: null });
check("an unknown target writes nothing", sortInto(tagged, none, "closed"), { ops: [], ask: null });

check("zones: do", zonesOf(tagged, "do"), ["A", "B", "due", "tag"]);
check("zones: drop", zonesOf(tagged, "drop"), ["C", "later", "untag"]);
check("zones: threshold A", [zonesOf(strict, "schedule"), zonesOf(strict, "delegate")], [["A", "later", "untag"], ["B", "C", "due", "tag"]]);
check("zones: no tag zones without an urgent tag", [zonesOf(bare, "do"), zonesOf(bare, "schedule")], [["A", "B", "due"], ["A", "B", "later"]]);
check("zones: none on the strip", zonesOf(tagged, "unsorted"), []);
check("zone B: exactly that, also for an A", lands("A → do, zone B", tagged, task("a", { priority: "A" }), "do", "B").ops, [{ set: "priority", value: "B" }, { addTag: "u" }]);
check("zone B below the threshold A", lands("A → delegate, zone B", strict, task("a", { priority: "A" }), "delegate", "B").ops, [{ set: "priority", value: "B" }, { addTag: "u" }]);
check("zone due: a date though a tag would do", lands("zone due", tagged, task("a", { priority: "A" }), "do", "due"), { ops: [], ask: "due" });
check("zone tag: the tag though the date does it", sortInto(tagged, late, "delegate", "tag"), { ops: [{ addTag: "u" }], ask: null });
check("zone tag: not twice", sortInto(tagged, task("t", { priority: "C", tags: [{ tag: "u" }] }), "delegate", "tag"), { ops: [], ask: null });
check("zone later: a date though nothing is due", lands("zone later", tagged, task("a", { priority: "A", tags: [{ tag: "u" }] }), "schedule", "later"), { ops: [{ removeTag: "u" }], ask: "later" });
check("zone untag: only the tag, no question", sortInto(ruleOf({ matrix_urgent_tag: "u", matrix_flag: true }, null, [{ id: "u" }]), { ...late, task: { ...late.task, flagged: true, tags: [{ tag: "u" }] } }, "drop", "untag"), { ops: [{ removeTag: "u" }], ask: null });

// 2026-03-10 is a Tuesday, 2026-03-15 a Sunday.
check("days: due", dayChoices("due", "2026-03-10"), [["today", "2026-03-10"], ["tomorrow", "2026-03-11"], ["week", "2026-03-15"]]);
check("days: this week on a Sunday is today", dayChoices("due", "2026-03-15")[2], ["week", "2026-03-15"]);
check("days: later", dayChoices("later", "2026-03-10"), [["next-week", "2026-03-16"], ["month", "2026-04-10"]]);
check("days: next week on a Sunday and a Monday", [dayChoices("later", "2026-03-15")[0][1], dayChoices("later", "2026-03-16")[0][1]], ["2026-03-16", "2026-03-23"]);
check("days: a month on from the 31st, over the year", [dayChoices("later", "2026-01-31")[1][1], dayChoices("later", "2026-12-31")[1][1]], ["2026-02-28", "2027-01-31"]);

console.log(`web matrix: ${doc.cases.length} cases, ${failed} failed`);
process.exit(failed ? 1 : 0);
