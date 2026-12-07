-- SPDX-FileCopyrightText: 2026 Marc Seibert
--
-- SPDX-License-Identifier: AGPL-3.0-or-later

-- Timeboxes (ADR 0157): a new kind of object, a fixed room in the day.
--
-- `object.kind` has a CHECK listing the kinds, so the table is rebuilt as in
-- 0022_habit.sql, with foreign keys off and checked before the commit.
CREATE TABLE object_new (
    id              INTEGER PRIMARY KEY,
    uuid            BLOB NOT NULL UNIQUE CHECK (length(uuid) = 16),
    kind            TEXT NOT NULL
                        CHECK (kind IN ('folder', 'project', 'task', 'tag', 'link', 'clock',
                                        'reminder', 'scope', 'comment', 'attachment',
                                        'settings', 'calendar', 'appointment', 'template',
                                        'perspective', 'habit_entry', 'checklist_item',
                                        'timebox')),
    created         TEXT NOT NULL,
    modified        TEXT NOT NULL,
    -- The account's change number of the last change to this object.
    seq             INTEGER NOT NULL,
    -- A tombstone: kept until compaction so a client that was away learns
    -- of the deletion (ADR 0004 §7).
    deleted_at      TEXT,
    author_device   TEXT,
    author_kind     TEXT CHECK (author_kind IN ('human', 'agent')),
    CHECK ((author_device IS NULL) = (author_kind IS NULL))
);

INSERT INTO object_new (id, uuid, kind, created, modified, seq, deleted_at, author_device, author_kind)
    SELECT id, uuid, kind, created, modified, seq, deleted_at, author_device, author_kind FROM object;

DROP TABLE object;
ALTER TABLE object_new RENAME TO object;
CREATE INDEX object_by_seq ON object (seq);

-- A room in the day for what a search names (ADR 0157 §1).
CREATE TABLE timebox (
    object          INTEGER PRIMARY KEY REFERENCES object (id) ON DELETE CASCADE,
    title           TEXT NOT NULL,
    color           TEXT,
    windows         TEXT,
    text            TEXT,
    chips           TEXT,
    hide_outside    INTEGER NOT NULL DEFAULT 0 CHECK (hide_outside IN (0, 1)),
    position        INTEGER NOT NULL DEFAULT 0
);
