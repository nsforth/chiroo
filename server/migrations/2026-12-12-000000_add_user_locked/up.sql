-- locked: blocks the user at the authentication layer. A locked user gets 401
-- on every authenticated request (cookie session and stateless Bearer alike)
-- and cannot obtain a new session through the OIDC callback. Existing sessions
-- are kept (they are blocked per-request and expire on their own), so
-- unlocking restores access. Admins cannot be locked or deleted through the
-- admin API — demote them first (CLI / internal API).
ALTER TABLE users ADD COLUMN locked BOOLEAN NOT NULL DEFAULT FALSE;
