-- Opaque session token for the access_token cookie. The raw token (128 random
-- bits, base64) is sent to the client in the cookie; only its SHA-256 hex
-- digest is stored, so a DB dump cannot be used to replay a session.
-- Lookups always compare against a 64-char SHA-256 hex digest, which can never
-- equal the empty-string placeholder of pre-migration rows.
ALTER TABLE sessions ADD COLUMN cookie_token_hash TEXT NOT NULL DEFAULT '';

CREATE INDEX sessions_cookie_token_hash_idx ON sessions (cookie_token_hash);
