-- SPDX-FileCopyrightText: 2026 Marc Seibert
--
-- SPDX-License-Identifier: AGPL-3.0-or-later

-- The account's note service (ADR 0153 §7): where a task or project is
-- handed over as a note. A table of its own, not a column of `settings`:
-- settings are an object and travel to every client, and the token must
-- not. `sealed` is the token under XChaCha20-Poly1305 with the server's
-- key, the 24-byte nonce first, as a calendar's source is sealed; NULL
-- for a service without a token. One row at most.
CREATE TABLE handover_service (
    id      INTEGER PRIMARY KEY CHECK (id = 1),
    url     TEXT NOT NULL,
    format  TEXT NOT NULL CHECK (format IN ('org', 'markdown')),
    sealed  BLOB CHECK (sealed IS NULL OR length(sealed) > 40)
);
