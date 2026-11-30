// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The quadrants of web/lib/matrix.js against the cases samu-core meets as
// well (ADR 0149 §4): testdata/matrix/cases.json. Run by `make check` with
// node, no packages.

import { readFileSync } from "node:fs";

const root = new URL("../../", import.meta.url);
const { QUADRANTS, quadrantOf, ruleOf, tagTree, urgent } = await import(new URL("web/lib/matrix.js", root));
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

console.log(`web matrix: ${doc.cases.length} cases, ${failed} failed`);
process.exit(failed ? 1 : 0);
