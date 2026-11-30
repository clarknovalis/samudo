// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Drawings (ADR 0150 §5): an attachment that an editor can open again,
//! and whose file may therefore be replaced.

/// What the name of a drawing ends in: an SVG that carries its scene.
pub const DRAWING_SUFFIX: &str = ".excalidraw.svg";

/// The media type of a drawing.
pub const DRAWING_MEDIA_TYPE: &str = "image/svg+xml";

/// Whether an attachment with this name and type is a drawing. The name
/// decides together with the type: any other SVG is a picture.
#[must_use]
pub fn is_drawing(name: &str, media_type: &str) -> bool {
    let kind = media_type.split(';').next().unwrap_or_default().trim();
    kind.eq_ignore_ascii_case(DRAWING_MEDIA_TYPE)
        && name.len() > DRAWING_SUFFIX.len()
        && name
            .get(name.len() - DRAWING_SUFFIX.len()..)
            .is_some_and(|end| end.eq_ignore_ascii_case(DRAWING_SUFFIX))
}

#[cfg(test)]
mod tests {
    use super::is_drawing;

    #[test]
    fn a_drawing_is_an_svg_with_the_suffix() {
        assert!(is_drawing("plan.excalidraw.svg", "image/svg+xml"));
        assert!(is_drawing(
            "Plan.Excalidraw.SVG",
            "image/svg+xml; charset=utf-8"
        ));
        assert!(is_drawing("ä.excalidraw.svg", "image/svg+xml"));
        // Any other SVG is a picture, and the name alone is not enough.
        assert!(!is_drawing("plan.svg", "image/svg+xml"));
        assert!(!is_drawing("plan.excalidraw.svg", "image/png"));
        assert!(!is_drawing(".excalidraw.svg", "image/svg+xml"));
        assert!(!is_drawing("", "image/svg+xml"));
    }
}
