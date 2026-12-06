-- last_login_at: the most recent OIDC authentication of the user (login
-- callback or session refresh). Used by admin statistics to classify users as
-- active/inactive. NULL means the user never signed in through the cookie
-- flow (e.g. service users authenticating only with stateless Bearer tokens).
ALTER TABLE users ADD COLUMN last_login_at TIMESTAMPTZ;

-- Best-effort backfill: the latest login among currently live sessions.
-- sessions.created_at is the first login of that provider session (it is not
-- updated on refresh) and expired sessions are deleted periodically, so users
-- whose sessions are all gone stay NULL until their next login/refresh.
UPDATE users u
SET last_login_at = s.last_login
FROM (
    SELECT user_id, MAX(created_at) AS last_login
    FROM sessions
    GROUP BY user_id
) s
WHERE u.id = s.user_id;

-- Btree indexes for the admin statistics aggregations (time-range scans).
CREATE INDEX chats_created_at_idx ON chats (created_at);
CREATE INDEX scenarios_created_at_idx ON scenarios (created_at);
CREATE INDEX users_created_at_idx ON users (created_at);
CREATE INDEX votes_created_at_idx ON votes (created_at);
CREATE INDEX documents_created_at_idx ON documents (created_at);
-- Range scans over the login timestamp (active-user classification).
CREATE INDEX users_last_login_at_idx ON users (last_login_at);
