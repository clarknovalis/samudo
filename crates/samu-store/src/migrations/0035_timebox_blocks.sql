-- SPDX-FileCopyrightText: 2026 Marc Seibert
--
-- SPDX-License-Identifier: AGPL-3.0-or-later

-- Blocks of time placed by hand (ADR 0157 §9): a timebox with a start and
-- an end instead of windows, and the occurrence of a template it moves or
-- skips. Columns with no default: no rebuild, every box stays a template.
ALTER TABLE timebox ADD COLUMN start_at TEXT;
ALTER TABLE timebox ADD COLUMN end_at TEXT;
ALTER TABLE timebox ADD COLUMN template BLOB CHECK (template IS NULL OR length(template) = 16);
ALTER TABLE timebox ADD COLUMN replaces TEXT;
