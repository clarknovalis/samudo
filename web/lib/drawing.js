// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What a drawing is and where its editor may be (ADR 0150 §3, §5, §7).
// No DOM in here: web/tests/drawing.mjs runs it with node.

// What the name of a drawing ends in: an SVG that carries its scene
// (samu-core, `drawing::DRAWING_SUFFIX`).
export const DRAWING_SUFFIX = ".excalidraw.svg";
export const DRAWING_TYPE = "image/svg+xml";

// Whether an attachment is a drawing: the name decides together with the
// type, any other SVG is a picture.
export function isDrawing(attachment) {
  const name = String(attachment?.name ?? "").toLowerCase();
  const type = String(attachment?.media_type ?? "").split(";")[0].trim().toLowerCase();
  return type === DRAWING_TYPE && name.length > DRAWING_SUFFIX.length && name.endsWith(DRAWING_SUFFIX);
}

// Where the editor is, as { address, origin }, or null: none named, an
// address that is none, or one at this page's own origin. The frame runs
// scripts and keeps its origin, which is safe only while that is not ours.
export function editorAt(address, here) {
  if (!address) return null;
  let url;
  try {
    url = new URL(address);
  } catch {
    return null;
  }
  if (!/^https?:$/.test(url.protocol)) return null;
  if (url.origin === "null" || url.origin === here) return null;
  return { address: url.href, origin: url.origin };
}

// The file name of a new drawing on something titled `title`: nothing a
// file system or a link would stumble over, and not endless.
export function drawingName(title, fallback) {
  const clean = String(title ?? "")
    .replace(/[\u0000-\u001f\u007f/\\:*?"<>|]+/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/^\.+/, "");
  const stem = [...clean].slice(0, 60).join("").trim() || fallback;
  return `${stem}${DRAWING_SUFFIX}`;
}

// Whether someone else saved since this drawing was loaded: the
// attachment points at another file than the one the frame started from
// or last wrote. One that is gone is no conflict; the write says so.
export function savedElsewhere(base, attachment) {
  return Boolean(attachment) && attachment.blob !== base;
}
