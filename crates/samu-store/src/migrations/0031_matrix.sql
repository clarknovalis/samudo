-- SPDX-FileCopyrightText: 2026 Marc Seibert
--
-- SPDX-License-Identifier: AGPL-3.0-or-later

-- The matrix (ADR 0149 §9): its three settings in the account, NULL for
-- the defaults (important from `B`, no urgent tag, the flag does not
-- count), and a perspective's own as JSON, NULL for the account's.
-- Without a rebuild.
ALTER TABLE settings ADD COLUMN matrix_important TEXT;
ALTER TABLE settings ADD COLUMN matrix_urgent_tag BLOB
    CHECK (matrix_urgent_tag IS NULL OR length(matrix_urgent_tag) = 16);
ALTER TABLE settings ADD COLUMN matrix_flag INTEGER;
ALTER TABLE perspective ADD COLUMN matrix TEXT;
