-- SPDX-FileCopyrightText: 2026 Marc Seibert
--
-- SPDX-License-Identifier: AGPL-3.0-or-later

-- Folders and tags come up for review as projects do (ADR 0156 §1): the
-- same three columns. Columns with no default: no rebuild, and no change
-- number, since every row stays without an interval.
ALTER TABLE folder ADD COLUMN review_interval TEXT;
ALTER TABLE folder ADD COLUMN next_review TEXT;
ALTER TABLE folder ADD COLUMN last_reviewed TEXT;
ALTER TABLE tag ADD COLUMN review_interval TEXT;
ALTER TABLE tag ADD COLUMN next_review TEXT;
ALTER TABLE tag ADD COLUMN last_reviewed TEXT;
