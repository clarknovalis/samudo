// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What the amount picker of a habit with a unit takes (ADR 0091 §6): a
// whole number from 1 to 100000, and a day not after today. Apart from
// habits.js, so that node can test it without a page.

export const MAX_AMOUNT = 100000;

// The amount typed, or null when it is none.
export function readAmount(text) {
  const t = String(text ?? "").trim();
  if (!/^\d+$/.test(t)) return null;
  const n = Number(t);
  return n >= 1 && n <= MAX_AMOUNT ? n : null;
}

// The day picked, or null when it is none or after `today`; both
// `YYYY-MM-DD`, which compare as text.
export function readDay(text, today) {
  const t = String(text ?? "").trim();
  if (!/^\d{4}-\d{2}-\d{2}$/.test(t)) return null;
  return t <= today ? t : null;
}
