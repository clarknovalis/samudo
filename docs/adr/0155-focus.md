---
number: 0155
title: Focus – narrow every view to one folder, project or tag inside the chosen scope, kept per device, shown under the logo
status: accepted
date: 2026-12-07
adds_to: ["0035", "0043", "0094", "0142"]
---

# 0155 – Focus

## Context

A scope (ADR 0035) is a named lens, defined on the server, chosen per
device. It is the right tool for a lasting split such as "Work" and
"Private". It is the wrong tool for the quick move of OmniFocus's Focus or
Emacs's `narrow-to-region`: "only this folder for the next hour", then
back. Doing that with scopes means creating, ticking and later deleting a
scope, and the definition travels to every device.

The wish: focus on a folder, a project or a tag; everything else is
hidden; a blue section "Focus: XY" directly under the logo in the left
bar says so, and the folded bar shows only a focus symbol.

## Decision

1. **A focus is one id**: a folder, a project or a tag. No new object, no
   name, nothing on the server. A device has at most one focus.
2. **It narrows inside the scope.** A task or project is shown when the
   scope shows it (ADR 0035 §2, with filter and own scopes, ADR 0043,
   0094) *and* the focus covers it. The focus covers by the scope's member
   rule with `only` and the focus as the single member: a folder with
   everything below it, a tag with its children, a project with its tasks,
   a task through its tags and its project's tags. The inbox is not
   covered. A focus never shows what the scope hides.
3. **The rule lives in `samu-core`**, in the lens of `samu_core::scope`,
   which takes the focus beside the scope. No client filters on its own.
4. **Routes:** every route that takes `scope=` takes `focus=<id>` too, with
   the same meaning in `/available`, `/available/projects`,
   `/available/folders`, `/blocks`, `/habits`, `/forecast`,
   `/clocks/report` and `/report`. `/appointments` does not: a scope
   reaches appointments only through its calendars (ADR 0047 §12). An id
   that is not a live folder, project or tag gives 404, as an unknown
   scope does. Without `focus` nothing changes.
5. **What is due outside** (ADR 0035 §6) counts against the scope alone,
   not against the focus: the focus is chosen on purpose and short-lived,
   the header hint is for the gap a rule leaves unnoticed.
6. **Kept per device**, like the choice of scope (ADR 0035 §4): the web in
   `localStorage` per account, the CLI in its configuration per profile,
   the app in its cache. Changing the scope keeps the focus. A focus
   whose object is gone counts as none and is cleared; one the scope
   hides stays, the views are then empty, and the indicator says why.
7. **Web:**
   - **Indicator:** directly under the logo in the left bar a blue section
     "Focus: <icon> <title>" with a button ✕ that widens. A click on the
     title opens the focused object. Folded bar (ADR 0055): only 🎯, with
     the title as tooltip; a click widens.
   - **Left bar:** shows only the focused subtree, its path above it
     greyed; the fixed views and perspectives stay and show their
     focused content. A focused tag shows the tag with its children.
   - **Entry:** "Focus" in the menu of a folder or project in the
     sidebar; action `focus.narrow` with key `F` opens a palette of the
     folders, projects and tags to focus on, whatever the focus now is;
     `focus.widen` with key `W`. Tags have no place in the sidebar, so the
     palette is their way in.
8. **CLI:** `samu focus <folder|project|tag>` sets the profile's focus,
   `samu focus` prints it, `samu focus --widen` clears it. `--focus <id>`
   and `--no-focus` on every command that takes `--scope`.
9. **Emacs:** `samu-narrow` (`C-x n n` in samu buffers) asks for a folder,
   project or tag, `samu-widen` (`C-x n w`) clears it, for this Emacs, as
   `samu-scope` is; the header of a view names it beside the scope. The
   package passes `--focus` on, and `--no-focus` where it wants
   everything, as it passes `--no-scope`.
10. **App:** the same lens through `samu-mobile`; a blue strip under the
    header, entries in the long-press menu of the project tree. Comes as
    its own task after the web.

## Consequences

- `samu-api` gets no new type: `focus` is a query parameter. It gets a new
  version only if a query struct of the client crate carries it.
- `samu-core`: `Lens::new` takes `focus: Option<Id>`; tests for each kind
  of focus, for focus inside `except`, for a focus the scope hides, and for
  the inbox.
- `samu-server`, replica: the parameter on each route of §4.
- Web: `focus.js` for the state and the indicator; the sidebar draws the
  subtree; headless-Chromium test for narrow, widen and the folded bar.
- No migration.

## Changes

None yet.
