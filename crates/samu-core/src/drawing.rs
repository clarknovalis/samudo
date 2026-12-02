// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Drawings (ADR 0150 §5): an attachment that an editor can open again,
//! and whose file may therefore be replaced.

/// What the name of a sketch ends in: an SVG that carries its scene.
pub const DRAWING_SUFFIX: &str = ".excalidraw.svg";

/// What the name of a diagram ends in (ADR 0150 §14): an SVG that carries
/// its diagram.
pub const DIAGRAM_SUFFIX: &str = ".drawio.svg";

/// The media type of a drawing.
pub const DRAWING_MEDIA_TYPE: &str = "image/svg+xml";

/// The two kinds of drawing (ADR 0150 §14). Each opens in an editor of
/// its own; everything else about them is the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawingKind {
    Sketch,
    Diagram,
}

impl DrawingKind {
    /// What the name of a drawing of this kind ends in.
    #[must_use]
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Sketch => DRAWING_SUFFIX,
            Self::Diagram => DIAGRAM_SUFFIX,
        }
    }
}

/// The kind of drawing an attachment with this name and type is, if it
/// is one. The name decides together with the type: any other SVG is a
/// picture.
#[must_use]
pub fn drawing_kind(name: &str, media_type: &str) -> Option<DrawingKind> {
    let kind = media_type.split(';').next().unwrap_or_default().trim();
    if !kind.eq_ignore_ascii_case(DRAWING_MEDIA_TYPE) {
        return None;
    }
    [DrawingKind::Sketch, DrawingKind::Diagram]
        .into_iter()
        .find(|kind| {
            let suffix = kind.suffix();
            name.len() > suffix.len()
                && name
                    .get(name.len() - suffix.len()..)
                    .is_some_and(|end| end.eq_ignore_ascii_case(suffix))
        })
}

/// Whether an attachment with this name and type is a drawing.
#[must_use]
pub fn is_drawing(name: &str, media_type: &str) -> bool {
    drawing_kind(name, media_type).is_some()
}

#[cfg(test)]
mod tests {
    use super::{DrawingKind, drawing_kind, is_drawing};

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

    #[test]
    fn a_diagram_is_an_svg_with_its_own_suffix() {
        assert_eq!(
            drawing_kind("plan.excalidraw.svg", "image/svg+xml"),
            Some(DrawingKind::Sketch)
        );
        assert_eq!(
            drawing_kind("plan.drawio.svg", "image/svg+xml"),
            Some(DrawingKind::Diagram)
        );
        assert_eq!(
            drawing_kind("Plan.DrawIO.SVG", "image/svg+xml; charset=utf-8"),
            Some(DrawingKind::Diagram)
        );
        assert!(is_drawing("ä.drawio.svg", "image/svg+xml"));
        assert_eq!(drawing_kind("plan.drawio.svg", "image/png"), None);
        assert_eq!(drawing_kind(".drawio.svg", "image/svg+xml"), None);
        assert_eq!(drawing_kind("plan.drawio", "image/svg+xml"), None);
        assert_eq!(drawing_kind("plan.svg", "image/svg+xml"), None);
    }
}
