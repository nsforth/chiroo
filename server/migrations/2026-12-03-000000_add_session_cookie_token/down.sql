DROP INDEX IF EXISTS sessions_cookie_token_hash_idx;

ALTER TABLE sessions DROP COLUMN cookie_token_hash;
