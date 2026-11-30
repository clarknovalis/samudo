// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The quadrants of web/lib/matrix.js against the cases samu-core meets as
// well (ADR 0149 §4): testdata/matrix/cases.json. Run by `make check` with
// node, no packages.

import { readFileSync } from "node:fs";

const root = new URL("../../", import.meta.url);
const { QUADRANTS, nextSort, placed, quadrantOf, quadrantOrder, ruleOf, stripOrder, tagTree, urgent, urgentTagOf } = await import(new URL("web/lib/matrix.js", root));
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

console.log(`web matrix: ${doc.cases.length} cases, ${failed} failed`);
process.exit(failed ? 1 : 0);
