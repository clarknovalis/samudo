// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What the amount picker of a habit takes (web/lib/amount.js, ADR 0091
// §6). Run by `make check` with node, no packages.

const root = new URL("../../", import.meta.url);
const { readAmount, readDay } = await import(new URL("web/lib/amount.js", root));

let failed = 0;
let checks = 0;
const same = (what, got, want) => {
  checks += 1;
  if (got !== want) {
    failed += 1;
    console.error(`${what}\n  got  ${got}\n  want ${want}`);
  }
};

same("a number", readAmount("30"), 30);
same("with spaces", readAmount(" 45 "), 45);
same("the largest", readAmount("100000"), 100000);
same("zero is none", readAmount("0"), null);
same("past the largest", readAmount("100001"), null);
same("a fraction is none", readAmount("2.5"), null);
same("a sign is none", readAmount("-3"), null);
same("empty is none", readAmount(""), null);
same("nothing is none", readAmount(undefined), null);

same("today", readDay("2026-11-30", "2026-11-30"), "2026-11-30");
same("a day before", readDay("2026-11-02", "2026-11-30"), "2026-11-02");
same("tomorrow is none", readDay("2026-12-01", "2026-11-30"), null);
same("no date is none", readDay("gestern", "2026-11-30"), null);

if (failed) {
  console.error(`amount: ${failed} of ${checks} failed`);
  process.exit(1);
}
console.log(`amount: ${checks} checks passed`);
