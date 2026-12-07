---
number: 0156
title: Reviewing folders and tags – an interval per folder and tag, none by default; the review view shows a folder with its projects and a tag with its open tasks
status: accepted
date: 2026-12-07
adds_to: ["0037", "0088"]
---

# 0156 – Reviewing folders and tags

## Context

The review (ADR 0088) knows only projects. A folder such as "Areas/Health"
or a tag such as "@waiting" also wants a regular look: are the projects in
the folder still the right ones, is anything waiting too long. The wish:
folders and tags can appear in the review, not by default, switched on in
their settings.

## Decision

1. **Folders and tags get the review fields of a project** (ADR 0006,
   0088): `review_interval`, `next_review`, `last_reviewed`, with the same
   meaning and LWW per field. Without an interval there is no review;
   **a new folder or tag has none** (ADR 0088 §10), and nothing existing
   changes.
2. **When it is due is computed in `samu-core`** by the same function as
   for a project (ADR 0088 §1), generalised over the three kinds.
   Reviewed are an active folder and an active or on-hold tag (as a
   project on hold, ADR 0088 §1); a dropped one is not.
3. **"Reviewed" is the same field change** as for a project (ADR 0088 §3):
   `last_reviewed = now`, `next_review = null`, in one batch over
   `/changes`.
4. **Wire form** (`samu-api`, a new version with fixtures): the three
   fields on `Folder` and `Tag`; a route `GET /reviews` returns what is due
   of all three kinds, ordered by date, as `ReviewItem { kind, id, review }`,
   and takes `scope=` (and `focus=`, ADR 0155). A folder or tag is in the
   scope when the scope shows it, the same rule the sidebar uses.
   `/available/projects?review=true` stays as it is.
5. **Settings:** the inspector of a folder and of a tag gets the section
   "Review" a project has (ADR 0037 §3): interval (none, 1 week, 2 weeks,
   1 month, 3 months), next review, last reviewed, the button "Reviewed".
6. **Web, the view "Review"** (ADR 0088 §5) shows the due objects of all
   three kinds in one list by date:
   - a **folder** as a group with its active and held projects, each with
     status and next action, so one can hold, drop or open them;
   - a **tag** as a group with its open tasks, as in the tag view;
   - a **project** as before.

   Each header has "Reviewed"; `R` works on the group of the selected row.
   The count in the sidebar counts all three kinds, and a due folder or tag
   carries the small mark of a due project.
7. **CLI:** `samu reviews` lists what `GET /reviews` returns; `samu review
   <id>…` takes folders and tags as well as projects; `samu set <id>
   review_interval 1w` exists for every kind once the store knows the
   field.
8. **Emacs and app** follow as for projects (ADR 0088 §7–8): the mark and
   "Reviewed" in their menus. The app comes as its own task.

## Consequences

- `samu-store`: one numbered migration adds the three columns to `folder`
  and `tag`.
- `samu-api`: new version, fixtures `folder/review.json`, `tag/review.json`,
  `reviews.json`. An older reader skips the fields (ADR 0015).
- `samu-core`: `review_date` takes the three fields instead of a project;
  tests for folders and tags, held and dropped ones, and the scope.
- After setting intervals on many tags, many are due at once, as with
  projects; `next_review` puts them off.

## Changes

- 2026-12-07: §4 said a folder or tag is in the scope by "the same rule
  the sidebar uses", but the sidebar lists no tags. Settled in the
  build: a folder is there when the views show it; a tag unless it or a
  tag above it names another own scope (ADR 0094), and the members of a
  scope do not narrow tags; with a focus, only when the focus is the tag
  or one above it. §7: the value of `review_interval` is an ISO 8601
  span (`P1W`), as for a project; `samu review` takes a folder or tag by
  id or exact title, `samu set` by id.
