DROP INDEX IF EXISTS users_last_login_at_idx;
DROP INDEX IF EXISTS documents_created_at_idx;
DROP INDEX IF EXISTS votes_created_at_idx;
DROP INDEX IF EXISTS users_created_at_idx;
DROP INDEX IF EXISTS scenarios_created_at_idx;
DROP INDEX IF EXISTS chats_created_at_idx;

ALTER TABLE users DROP COLUMN last_login_at;