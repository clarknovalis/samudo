// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a hand-over as a note carries (ADR 0153): the text, the `meta`
//! part and the files with their names, put together from the account's
//! objects. Sending it is the server's business; nothing here does I/O.

use std::collections::{HashMap, HashSet};

use jiff::tz::TimeZone;

use crate::api::{
    AnyObject, Attachment, HANDOVER_VERSION, HandoverFile, HandoverMeta, Id, NoteFormat, Project,
    Tag, Tagging, Task,
};
use crate::export_org::{self, Hanging};
use crate::list_text;

/// Why there is nothing to hand over.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("no object {0}")]
    NotFound(Id),
    #[error("{0} is neither a task nor a project: only those are handed over")]
    Kind(Id),
    #[error("a note is written as org or markdown")]
    Format,
}

/// One hand-over, ready to send.
#[derive(Debug)]
pub struct Bundle<'a> {
    pub meta: HandoverMeta,
    /// The `note` part.
    pub text: String,
    /// How many tasks the text has.
    pub tasks: u32,
    /// The attachments in the order of `meta.files`.
    pub files: Vec<&'a Attachment>,
}

/// A file name without what could leave the folder or break a link
/// (ADR 0153 §5): path separators, control characters and the brackets
/// of a link become `_`; an empty name is `file`.
#[must_use]
pub fn safe_name(name: &str) -> String {
    let name: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || "/\\[]<>".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = name.trim_matches('.').trim();
    if name.is_empty() {
        "file".into()
    } else {
        name.to_owned()
    }
}

/// A name for each attachment, unique among them: the second of a name
/// gets `-2` before its extension, the third `-3`.
#[must_use]
pub fn file_names(attachments: &[&Attachment]) -> Vec<String> {
    let mut taken: HashSet<String> = HashSet::new();
    attachments
        .iter()
        .map(|a| {
            let name = safe_name(&a.name);
            let (stem, extension) = match name.rfind('.') {
                Some(dot) if dot > 0 => name.split_at(dot),
                _ => (name.as_str(), ""),
            };
            let mut candidate = name.clone();
            let mut n = 1;
            while !taken.insert(candidate.to_lowercase()) {
                n += 1;
                candidate = format!("{stem}-{n}{extension}");
            }
            candidate
        })
        .collect()
}

fn tag_titles(tags: &[Tagging], known: &HashMap<Id, Tag>) -> Vec<String> {
    let mut tags: Vec<&Tagging> = tags.iter().collect();
    tags.sort_by_key(|t| (t.position, t.tag));
    tags.iter()
        .filter_map(|t| known.get(&t.tag))
        .map(|t| t.title.clone())
        .collect()
}

/// The hand-over of the task or project `id` among `objects`: a task
/// with the tasks below it, a project with its tasks, the open ones and
/// with `all` the completed and dropped ones too. `url` is the object's
/// address in the web UI, where the caller knows one.
///
/// # Errors
///
/// When `id` is not among the objects, is neither a task nor a project,
/// or `format` is not one this version writes.
pub fn bundle<'a>(
    objects: &'a [AnyObject],
    id: Id,
    all: bool,
    format: NoteFormat,
    zone: &TimeZone,
    url: Option<String>,
) -> Result<Bundle<'a>, Error> {
    if !matches!(format, NoteFormat::Org | NoteFormat::Markdown) {
        return Err(Error::Format);
    }
    let top = objects
        .iter()
        .find(|o| o.id() == Some(id))
        .ok_or(Error::NotFound(id))?;
    let (project, task): (Option<&Project>, Option<&Task>) = match top {
        AnyObject::Project(p) => (Some(p), None),
        AnyObject::Task(t) => (None, Some(t)),
        _ => return Err(Error::Kind(id)),
    };
    let mut candidates: Vec<&Task> = objects
        .iter()
        .filter_map(|o| match o {
            AnyObject::Task(t) => Some(t),
            _ => None,
        })
        .filter(|t| all || (t.completed_at.is_none() && t.dropped_at.is_none()))
        .collect();
    candidates.sort_by_key(|t| (t.position, t.id));
    let mut below: HashSet<Id> = candidates
        .iter()
        .filter(|t| project.is_some() && t.project == Some(id))
        .map(|t| t.id)
        .collect();
    loop {
        let before = below.len();
        for t in &candidates {
            if t.parent.is_some_and(|p| p == id || below.contains(&p)) {
                below.insert(t.id);
            }
        }
        if below.len() == before {
            break;
        }
    }
    let mut flat: Vec<&Task> = task.into_iter().collect();
    flat.extend(
        candidates
            .into_iter()
            .filter(|t| t.id != id && below.contains(&t.id)),
    );
    let tasks = list_text::outline(&flat);

    let tags: HashMap<Id, Tag> = objects
        .iter()
        .filter_map(|o| match o {
            AnyObject::Tag(t) => Some((t.id, t.clone())),
            _ => None,
        })
        .collect();
    let mut hanging = Hanging::of(objects);
    // The files in the order the text names them: per owner the ones on
    // its comments, then its own.
    let mut files: Vec<&Attachment> = Vec::new();
    for owner in project
        .map(|p| p.id)
        .into_iter()
        .chain(tasks.iter().map(|t| t.id))
    {
        for comment in hanging.comments.get(&owner).into_iter().flatten() {
            files.extend(hanging.attachments.get(&comment.id).into_iter().flatten());
        }
        files.extend(hanging.attachments.get(&owner).into_iter().flatten());
    }
    let names = file_names(&files);
    hanging.files = files
        .iter()
        .zip(&names)
        .map(|(a, name)| (a.id, name.clone()))
        .collect();
    let listed = files
        .iter()
        .zip(&names)
        .map(|(a, name)| HandoverFile {
            name: name.clone(),
            media_type: a.media_type.clone(),
            sha256: a.blob.clone(),
            size: a.size,
        })
        .collect();

    let text = if format == NoteFormat::Markdown {
        list_text::markdown_full(&tasks, &hanging, zone, project)
    } else {
        export_org::task_list_full(&tasks, &tags, zone.clone(), hanging, project)
    };
    let (kind, title, tagged, created, modified) = match (project, task) {
        (Some(p), _) => ("project", &p.title, &p.tags, p.created, p.modified),
        (None, Some(t)) => ("task", &t.title, &t.tags, t.created, t.modified),
        (None, None) => return Err(Error::Kind(id)),
    };
    Ok(Bundle {
        meta: HandoverMeta {
            version: HANDOVER_VERSION,
            id,
            kind: kind.into(),
            title: export_org::one_line(title),
            source: format!("samu:{id}"),
            url,
            format,
            tags: tag_titles(tagged, &tags),
            created,
            modified,
            files: listed,
        },
        text,
        tasks: u32::try_from(tasks.len()).unwrap_or(u32::MAX),
        files,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests may unwrap")]

    use super::*;

    fn id(n: u32) -> String {
        format!("01900000-0000-7000-8000-{n:012}")
    }

    /// A project with an open task that has a closed child, a comment
    /// and three attachments, two of one name; and a task elsewhere.
    fn objects() -> Vec<AnyObject> {
        let at = "2026-03-01T12:00:00Z";
        let task = |n: u32, title: &str, extra: serde_json::Value| {
            let mut object = serde_json::json!({"id": id(n), "created": at, "modified": at,
                "title": title, "flagged": false, "sequential": false,
                "complete_with_last_child": false, "position": n});
            for (key, value) in extra.as_object().unwrap() {
                object[key] = value.clone();
            }
            serde_json::json!({"kind": "task", "object": object})
        };
        let file = |n: u32, owner: u32, name: &str, kind: &str| {
            serde_json::json!({"kind": "attachment", "object": {"id": id(n), "created": at,
                "modified": at, "owner": id(owner), "blob": format!("{n:064}"),
                "name": name, "media_type": kind, "size": n}})
        };
        serde_json::from_value(serde_json::json!([
            {"kind": "tag", "object": {"id": id(90), "created": at, "modified": at,
                "title": "Place/Office", "status": "active", "position": 0}},
            {"kind": "project", "object": {"id": id(1), "created": at, "modified": at,
                "title": "Gutter", "kind": "parallel", "status": "active", "flagged": false,
                "position": 0, "note": "Before winter",
                "tags": [{"tag": id(90), "position": 0}]}},
            task(2, "Get an offer", serde_json::json!({"project": id(1),
                "note": format!("See ![](samu:{})", id(21))})),
            task(3, "Measure", serde_json::json!({"project": id(1), "parent": id(2),
                "completed_at": "2026-03-02T09:00:00Z"})),
            task(4, "Elsewhere", serde_json::json!({})),
            {"kind": "comment", "object": {"id": id(10), "created": at, "modified": at,
                "owner": id(2), "body": "Called them"}},
            file(20, 10, "offer.pdf", "application/pdf"),
            file(21, 2, "roof.png", "image/png"),
            file(22, 2, "Offer.pdf", "application/pdf"),
            file(23, 4, "other.txt", "text/plain"),
        ]))
        .unwrap()
    }

    #[test]
    fn names_are_safe_and_unique() {
        assert_eq!(safe_name("../etc/pass[wd]"), "_etc_pass_wd_");
        assert_eq!(safe_name("  "), "file");
        assert_eq!(safe_name("a\tb<c>.txt"), "a_b_c_.txt");
        let objects = objects();
        let files: Vec<&Attachment> = objects
            .iter()
            .filter_map(|o| match o {
                AnyObject::Attachment(a) => Some(a),
                _ => None,
            })
            .collect();
        assert_eq!(
            file_names(&files),
            ["offer.pdf", "roof.png", "Offer-2.pdf", "other.txt"]
        );
    }

    #[test]
    fn a_project_goes_with_its_open_tasks_and_their_files() {
        let objects = objects();
        let bundle = bundle(
            &objects,
            id(1).parse().unwrap(),
            false,
            NoteFormat::Markdown,
            &TimeZone::UTC,
            Some("https://samudo.example/x".into()),
        )
        .unwrap();
        assert_eq!(bundle.tasks, 1, "the closed child stays behind");
        assert_eq!(bundle.meta.kind, "project");
        assert_eq!(bundle.meta.title, "Gutter");
        assert_eq!(bundle.meta.tags, ["Place/Office"]);
        assert_eq!(bundle.meta.source, format!("samu:{}", id(1)));
        let names: Vec<&str> = bundle.meta.files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["offer.pdf", "roof.png", "Offer-2.pdf"]);
        assert_eq!(bundle.files.len(), 3);
        assert_eq!(bundle.meta.files[1].sha256, bundle.files[1].blob);
        assert!(bundle.text.starts_with("# Gutter\n"), "{}", bundle.text);
        assert!(bundle.text.contains("See ![](roof.png)"), "{}", bundle.text);
        assert!(
            bundle.text.contains("[offer.pdf](offer.pdf)"),
            "{}",
            bundle.text
        );
        assert!(!bundle.text.contains("Measure"), "{}", bundle.text);
        assert!(!bundle.text.contains("Elsewhere"), "{}", bundle.text);
    }

    #[test]
    fn a_task_goes_with_everything_below_it_when_asked() {
        let objects = objects();
        let bundle = bundle(
            &objects,
            id(2).parse().unwrap(),
            true,
            NoteFormat::Org,
            &TimeZone::UTC,
            None,
        )
        .unwrap();
        assert_eq!(bundle.tasks, 2);
        assert_eq!(bundle.meta.kind, "task");
        assert!(
            bundle.text.starts_with("* TODO Get an offer\n"),
            "{}",
            bundle.text
        );
        assert!(bundle.text.contains("** DONE Measure\n"), "{}", bundle.text);
        assert!(
            bundle.text.contains("- [[file:Offer-2.pdf][Offer-2.pdf]]"),
            "{}",
            bundle.text
        );
    }

    #[test]
    fn what_is_no_task_or_project_is_refused() {
        let objects = objects();
        let zone = TimeZone::UTC;
        let of = |n: u32, format| {
            bundle(&objects, id(n).parse().unwrap(), false, format, &zone, None).map(|_| ())
        };
        assert_eq!(
            of(10, NoteFormat::Org),
            Err(Error::Kind(id(10).parse().unwrap()))
        );
        assert_eq!(
            of(99, NoteFormat::Org),
            Err(Error::NotFound(id(99).parse().unwrap()))
        );
        assert_eq!(of(1, NoteFormat::Unknown), Err(Error::Format));
    }
}
