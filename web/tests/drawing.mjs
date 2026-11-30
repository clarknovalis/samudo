// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

// What a drawing is and where its editor may be (ADR 0150 §3, §5, §7):
// web/lib/drawing.js. Run by `make check` with node, no packages.

import assert from "node:assert/strict";

const root = new URL("../../", import.meta.url);
const { isDrawing, editorAt, drawingName, savedElsewhere } = await import(new URL("web/lib/drawing.js", root));

const svg = (name, media_type = "image/svg+xml") => ({ name, media_type });

// The same cases as samu-core's `is_drawing`.
assert.equal(isDrawing(svg("plan.excalidraw.svg")), true);
assert.equal(isDrawing(svg("Plan.Excalidraw.SVG", "image/svg+xml; charset=utf-8")), true);
assert.equal(isDrawing(svg("ä.excalidraw.svg")), true);
assert.equal(isDrawing(svg("plan.svg")), false);
assert.equal(isDrawing(svg("plan.excalidraw.svg", "image/png")), false);
assert.equal(isDrawing(svg(".excalidraw.svg")), false);
assert.equal(isDrawing(svg("")), false);
assert.equal(isDrawing(null), false);

// An editor needs an address of its own.
const here = "https://tasks.example";
assert.deepEqual(editorAt("https://draw.example/", here), {
  address: "https://draw.example/",
  origin: "https://draw.example",
});
assert.deepEqual(editorAt("http://127.0.0.1:8493/x/", here), {
  address: "http://127.0.0.1:8493/x/",
  origin: "http://127.0.0.1:8493",
});
assert.equal(editorAt(undefined, here), null);
assert.equal(editorAt("", here), null);
assert.equal(editorAt("not an address", here), null);
assert.equal(editorAt("https://tasks.example/draw/", here), null);
assert.equal(editorAt("javascript:alert(1)", here), null);
assert.equal(editorAt("data:text/html,x", here), null);
// Another port is another origin.
assert.notEqual(editorAt("https://tasks.example:8443/", here), null);

// A name from a title.
assert.equal(drawingName("Garten planen", "Drawing"), "Garten planen.excalidraw.svg");
assert.equal(drawingName("  a/b\\c: d?  ", "Drawing"), "a b c d.excalidraw.svg");
assert.equal(drawingName("", "Drawing"), "Drawing.excalidraw.svg");
assert.equal(drawingName("///", "Drawing"), "Drawing.excalidraw.svg");
assert.equal(drawingName("..versteckt", "Drawing"), "versteckt.excalidraw.svg");
assert.equal(drawingName("x".repeat(200), "Drawing"), `${"x".repeat(60)}.excalidraw.svg`);
assert.equal(isDrawing(svg(drawingName("Übung 🙂", "Drawing"))), true);

// Saved elsewhere: the attachment points at another file.
assert.equal(savedElsewhere("aa", { blob: "aa" }), false);
assert.equal(savedElsewhere("aa", { blob: "bb" }), true);
assert.equal(savedElsewhere("aa", undefined), false);

console.log("drawing: ok");
