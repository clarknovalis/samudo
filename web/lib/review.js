// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What the view Review shows of a folder (ADR 0156 §6), apart from the
// page so it can be tested: its active and held projects, those of its
// subfolders too, by position, each with its first available open task.
// Whether a project is due or stuck comes from samu-core, not from here.

import { subtree } from "./placeops.js";

export function folderProjects(folder, { folders, projects, statuses }) {
  const below = subtree(folders, folder);
  return projects
    .filter((p) => below.has(p.folder) && ["active", "on_hold"].includes(p.status))
    .sort((a, b) => a.position - b.position)
    .map((project) => ({
      project,
      held: project.status === "on_hold",
      next:
        statuses
          .filter((s) => s.task.project === project.id && !s.task.completed_at && !s.task.dropped_at && s.available)
          .sort((a, b) => a.task.position - b.task.position)[0]?.task ?? null,
    }));
}
