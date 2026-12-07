-- SPDX-FileCopyrightText: 2026 Marc Seibert
--
-- SPDX-License-Identifier: AGPL-3.0-or-later

-- The account's location for the sun of the calendar (ADR 0158 §1), as
-- JSON `{"latitude", "longitude"}` with two decimals; NULL for none.
-- Without a rebuild.
ALTER TABLE settings ADD COLUMN location TEXT;
