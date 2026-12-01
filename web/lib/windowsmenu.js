// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// The button in the header with the four window layouts (ADR 0151 §3),
// and `i` for the inspector alone (§4). The layouts themselves are in
// windows.js; the sidebar reads its step from there.

import { $, el, replace } from "./dom.js";
import { state, update } from "./state.js";
import { tr } from "./i18n.js";
import { PRESETS, choosePreset, detailClosed, layout, presetOf, setDetail } from "./windows.js";

const TITLES = {
  all: tr("Alles"),
  "no-detail": tr("Ohne Inspektor"),
  "no-side": tr("Ohne Leiste"),
  middle: tr("Nur Mitte"),
};

let open = false;
// Opened by its key: the current layout takes the focus once drawn.
let focusCurrent = false;

export const windowsMenuOpen = () => open;

export function closeWindowsMenu() {
  if (!open) return;
  open = false;
  update({});
}

export function openWindowsMenu() {
  open = true;
  focusCurrent = true;
  update({});
}

// A closed inspector leaves the screen at once, also when a task had
// brought it (§2).
const patchFor = () => (detailClosed() ? { pane: "list" } : {});

function choose(id) {
  choosePreset(id);
  open = false;
  update(patchFor());
  $("windows-button").focus();
}

// `i`: open ↔ closed for the kind of view on screen.
export function toggleInspector() {
  setDetail(layout().detail === "closed" ? "open" : "closed");
  update(patchFor());
}

// The layout as a picture: sidebar, middle, inspector.
const picture = (preset) =>
  el("span", { class: "window-picture", "aria-hidden": "true" }, [
    el("span", { class: preset.side ? "on" : null }),
    el("span", { class: "on" }),
    el("span", { class: preset.detail ? "on" : null }),
  ]);

export function renderWindows() {
  const button = $("windows-button");
  const menu = $("windows-menu");
  button.setAttribute("aria-expanded", String(open));
  menu.hidden = !open;
  if (!open) return;
  const current = presetOf(layout());
  replace(
    menu,
    PRESETS.map((preset) =>
      el(
        "button",
        {
          type: "button",
          role: "menuitemradio",
          "aria-checked": String(preset.id === current),
          class: preset.id === current ? "current" : null,
          onclick: () => choose(preset.id),
        },
        [picture(preset), el("span", { text: TITLES[preset.id] })],
      ),
    ),
  );
  if (focusCurrent) {
    focusCurrent = false;
    menu.querySelector(".current")?.focus();
  }
}

export function wireWindows() {
  const button = $("windows-button");
  const menu = $("windows-menu");
  button.addEventListener("click", () => {
    open = !open;
    update({});
  });
  document.addEventListener("click", (event) => {
    if (open && !event.target.closest(".windows")) closeWindowsMenu();
  });
  // While it is open the menu keeps the keys: the arrows walk the four,
  // Escape closes and gives the button the focus, Enter is the button's
  // own. Nothing reaches the keys of the page, where Enter opens a task.
  button.parentNode.addEventListener("keydown", (event) => {
    if (!open) return;
    event.stopPropagation();
    const items = [...menu.querySelectorAll("button")];
    const at = items.indexOf(document.activeElement);
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      const step = event.key === "ArrowDown" ? 1 : -1;
      items[(at + step + items.length) % items.length]?.focus();
    } else if (event.key === "Escape") {
      closeWindowsMenu();
      button.focus();
    } else return;
    event.preventDefault();
  });
}

// What a click on a row adds to its selection: with the inspector closed
// nothing, so the click only selects (§2).
export const opening = () => (detailClosed() ? {} : { pane: "detail" });

// Leaving the full view of a task: with the inspector closed the task
// leaves the screen with it, as it came by a double click (§2).
export const leaveFull = () => ({ full: false, ...(detailClosed() ? { pane: "list" } : {}) });

// The inspector's column is gone: closed, and nothing has asked for it.
export const detailGone = () => detailClosed() && state.pane === "list";
