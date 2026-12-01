// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// Window layouts (ADR 0151) in web/lib/windows.js: the kind of a view,
// what this browser kept made to count, and the changes on it. Run by
// `make check` with node, no packages; synthetic data only.

const root = new URL("../../", import.meta.url);
const { KINDS, PRESETS, keptOf, kindOf, layoutOf, presetOf, withDetail, withPreset, withSide } = await import(
  new URL("web/lib/windows.js", root)
);

let failed = 0;
let checks = 0;
const check = (what, got, want) => {
  checks += 1;
  const g = JSON.stringify(got);
  const w = JSON.stringify(want);
  if (g !== w) {
    failed += 1;
    console.error(`${what}\n  got  ${g}\n  want ${w}`);
  }
};

// --- The kind of what is on screen (§5) ---------------------------------

check("the calendar is its own kind", kindOf({ kind: "calendar" }, "list"), "calendar");
check("the report is its own kind", kindOf({ kind: "time" }, "list"), "report");
check("a project as a board", kindOf({ kind: "project" }, "board"), "board");
check("a perspective as the matrix", kindOf({ kind: "perspective" }, "matrix"), "matrix");
check("a table counts as a list", kindOf({ kind: "inbox" }, "table"), "list");
check("the forecast is a list", kindOf({ kind: "forecast" }, "list"), "list");
check("a search is a list", kindOf({ kind: "search" }, "list"), "list");
check("no view is a list", kindOf(null, undefined), "list");
check(
  "every kind is reached",
  [...new Set([kindOf({ kind: "inbox" }, "list"), kindOf({}, "board"), kindOf({}, "matrix"), kindOf({ kind: "calendar" }), kindOf({ kind: "time" })])],
  KINDS,
);

// --- What was kept -------------------------------------------------------

check("nothing kept", keptOf(null), {});
check("not JSON", keptOf("{oops"), {});
check("an array", keptOf("[1,2]"), {});
check(
  "unknown kinds, steps and values are dropped",
  keptOf(JSON.stringify({ list: { side: "narrow", detail: "closed" }, calendar: { side: "wide", detail: "closed" }, board: { side: 3 }, other: { side: "full" }, matrix: "x" })),
  { list: { side: "narrow", detail: "closed" }, calendar: { detail: "closed" } },
);

// --- The layout of a kind -------------------------------------------------

check("without a choice: the old step, inspector open", layoutOf({}, "list", "narrow"), { side: "narrow", detail: "open" });
check("without a choice and without an old step", layoutOf({}, "calendar", null), { side: "full", detail: "open" });
check("an unknown old step counts as full", layoutOf({}, "calendar", "wide"), { side: "full", detail: "open" });
check("a kind's own choice wins", layoutOf({ calendar: { side: "hidden", detail: "closed" } }, "calendar", "narrow"), { side: "hidden", detail: "closed" });
check("half a choice takes the rest from the fallback", layoutOf({ calendar: { detail: "closed" } }, "calendar", "narrow"), { side: "narrow", detail: "closed" });

// --- Changes belong to one kind ----------------------------------------

{
  const kept = withDetail({}, "calendar", "narrow", "closed");
  check("closing the inspector in the calendar", kept, { calendar: { side: "narrow", detail: "closed" } });
  check("leaves the list as it was", layoutOf(kept, "list", "narrow"), { side: "narrow", detail: "open" });
  check("and opens again", layoutOf(withDetail(kept, "calendar", "narrow", "open"), "calendar", "narrow").detail, "open");
  const hidden = withSide(kept, "list", "narrow", "hidden");
  check("hiding the sidebar in the list", layoutOf(hidden, "list", "narrow"), { side: "hidden", detail: "open" });
  check("leaves the calendar as it was", layoutOf(hidden, "calendar", "narrow"), { side: "narrow", detail: "closed" });
  check("an unknown step changes nothing", withSide(kept, "list", "narrow", "wide"), kept);
}

// --- The four layouts of the menu (§3) -----------------------------------

check("the four layouts", PRESETS.map((p) => p.id), ["all", "no-detail", "no-side", "middle"]);
for (const preset of PRESETS) {
  for (const start of ["full", "narrow", "hidden"]) {
    const kept = withPreset({}, "list", start, preset.id);
    check(`${preset.id} from ${start} is ${preset.id}`, presetOf(layoutOf(kept, "list", start)), preset.id);
  }
}
check("a narrow sidebar stays narrow", layoutOf(withPreset({}, "list", "narrow", "no-detail"), "list", "narrow"), { side: "narrow", detail: "closed" });
check("a hidden sidebar comes back full", layoutOf(withPreset({}, "list", "hidden", "all"), "list", "hidden"), { side: "full", detail: "open" });
check("middle only", layoutOf(withPreset({}, "board", "full", "middle"), "board", "full"), { side: "hidden", detail: "closed" });
check("an unknown layout changes nothing", withPreset({ list: { side: "narrow" } }, "list", "full", "nope"), { list: { side: "narrow" } });
check("a narrow sidebar with the inspector is `all`", presetOf({ side: "narrow", detail: "open" }), "all");

if (failed) {
  console.error(`windows: ${failed} of ${checks} failed`);
  process.exit(1);
}
console.log(`windows: ${checks} checks`);
