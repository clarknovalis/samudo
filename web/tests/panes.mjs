// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The bar and its pane (ADR 0159) in web/lib/panes.js: the open entry,
// the kind of its pane, the pick, and what this browser kept. Run by
// `make check` with node, no packages; synthetic data only.

const root = new URL("../../", import.meta.url);
const { NO_PICK, PERSPECTIVES, entryOf, isFolded, keptOf, paneKind, pickOf, pickedIn, projectIn, withFolded } = await import(
  new URL("web/lib/panes.js", root)
);

let failed = 0;
let checks = 0;
const check = (what, got, want) => {
  checks += 1;
  const g = JSON.stringify(got);
  const w = JSON.stringify(want);
  if (g !== w) {
    failed += 1;
    console.error(`FAIL ${what}: got ${g}, want ${w}`);
  }
};

const order = ["view:inbox", "view:everything", "view:today", "perspective:p1", PERSPECTIVES];

check("a fixed view is its own entry", entryOf({ kind: "today" }, null, order), "view:today");
check("a project belongs to Projects", entryOf({ kind: "project", project: "x" }, null, order), "view:everything");
check("a perspective in the bar is its entry", entryOf({ kind: "perspective", perspective: "p1" }, null, order), "perspective:p1");
check("a perspective not in the bar belongs to Perspectives", entryOf({ kind: "perspective", perspective: "p2" }, null, order), PERSPECTIVES);
check("without Perspectives in the bar it has none", entryOf({ kind: "perspective", perspective: "p2" }, null, order.slice(0, 4)), null);
check("Perspectives chosen in the bar wins", entryOf({ kind: "today" }, PERSPECTIVES, order), PERSPECTIVES);
check("Perspectives chosen but hidden does not", entryOf({ kind: "today" }, PERSPECTIVES, order.slice(0, 4)), "view:today");

check("the inbox has no pane", paneKind("view:inbox"), "none");
check("the report has no pane", paneKind("view:time"), "none");
check("projects", paneKind("view:everything"), "projects");
check("stuck lists projects", paneKind("view:stuck"), "projects");
check("today lists tags", paneKind("view:today"), "tags");
check("Tags lists tags", paneKind("view:tags"), "tags");
check("flagged lists tags", paneKind("view:flagged"), "tags");
check("forecast has days", paneKind("view:forecast"), "days");
check("the calendar", paneKind("view:calendar"), "calendar");
check("review", paneKind("view:review"), "review");
check("perspectives", paneKind(PERSPECTIVES), "perspectives");
check("an unknown view has none", paneKind("view:nope"), "none");
check("a perspective by default groups by project", paneKind("perspective:a", { id: "a" }), "projects");
check("grouped by folder lists projects", paneKind("perspective:a", { arrange: { group: "folder" } }), "projects");
check("grouped by tag lists tags", paneKind("perspective:a", { arrange: { group: "tag" } }), "tags");
check("a block perspective lists tags", paneKind("perspective:a", { blocks: [{ view: "today" }] }), "tags");
check("a deleted perspective has none", paneKind("perspective:a", null), "none");

const one = pickOf(NO_PICK, "view:today", "t1");
check("a click picks one", one, { entry: "view:today", ids: ["t1"] });
check("another click picks the other", pickOf(one, "view:today", "t2"), { entry: "view:today", ids: ["t2"] });
check("the same click clears", pickOf(one, "view:today", "t1"), { entry: "view:today", ids: [] });
const two = pickOf(one, "view:today", "t2", true);
check("the modifier adds", two, { entry: "view:today", ids: ["t1", "t2"] });
check("the modifier takes away", pickOf(two, "view:today", "t1", true), { entry: "view:today", ids: ["t2"] });
check("a pick of another entry is gone", pickOf(two, "view:flagged", "t3", true), { entry: "view:flagged", ids: ["t3"] });
check("picked in its own entry", pickedIn(two, "view:today"), ["t1", "t2"]);
check("nothing picked in another", pickedIn(two, "view:forecast"), []);

check("nothing kept", keptOf(null), { folded: [], titles: true, status: "remaining", calendarsOff: [] });
check("broken JSON", keptOf("{"), { folded: [], titles: true, status: "remaining", calendarsOff: [] });
check(
  "kept made to count",
  keptOf(JSON.stringify({ folded: ["view:today", 3, "view:today"], titles: false, status: "nope", calendarsOff: ["c1"] })),
  { folded: ["view:today"], titles: false, status: "remaining", calendarsOff: ["c1"] },
);
const folded = withFolded(keptOf(null), "view:calendar", true);
check("folded", isFolded(folded, "view:calendar"), true);
check("unfolded", isFolded(withFolded(folded, "view:calendar", false), "view:calendar"), false);
check("folding is per entry", isFolded(folded, "view:today"), false);

check("remaining holds active", projectIn("remaining", { status: "active" }), true);
check("remaining holds on hold", projectIn("remaining", { status: "on_hold" }), true);
check("remaining leaves completed out", projectIn("remaining", { status: "completed" }), false);
check("completed", projectIn("completed", { status: "completed" }), true);
check("dropped is not completed", projectIn("completed", { status: "dropped" }), false);
check("all", projectIn("all", { status: "dropped" }), true);

if (failed) {
  console.error(`panes: ${failed} of ${checks} failed`);
  process.exit(1);
}
console.log(`panes: ${checks} checks`);
