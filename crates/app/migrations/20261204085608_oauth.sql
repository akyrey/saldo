-- Phase 15: OAuth 2.1 for MCP clients (claude.ai connectors). Authentication
-- state like `sessions`: no events, not exported. Secrets are stored as
-- SHA-256 hashes only.

-- Clients registered anonymously (RFC 7591 Dynamic Client Registration).
CREATE TABLE oauth_clients (
    id             TEXT PRIMARY KEY,           -- the public client_id
    name           TEXT NOT NULL,
    redirect_uris  TEXT NOT NULL CHECK (json_valid(redirect_uris)),  -- JSON array
    created_at     TEXT NOT NULL,
    last_used_at   TEXT                        -- last authorization; NULL = never
) STRICT;

-- Authorization codes: single use, a few minutes.
CREATE TABLE oauth_codes (
    code_hash       TEXT PRIMARY KEY,
    client_id       TEXT NOT NULL REFERENCES oauth_clients (id) ON DELETE CASCADE,
    household_id    TEXT NOT NULL REFERENCES households (id) ON DELETE CASCADE,
    user_id         TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    redirect_uri    TEXT NOT NULL,
    code_challenge  TEXT NOT NULL,
    scope           TEXT NOT NULL,
    expires_at      TEXT NOT NULL
) STRICT;

-- One approved client for one member: its current access and refresh token.
CREATE TABLE oauth_grants (
    id                  TEXT PRIMARY KEY,
    household_id        TEXT NOT NULL REFERENCES households (id) ON DELETE CASCADE,
    user_id             TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    client_id           TEXT NOT NULL REFERENCES oauth_clients (id) ON DELETE CASCADE,
    scope               TEXT NOT NULL,
    access_token_hash   TEXT NOT NULL UNIQUE,
    access_expires_at   TEXT NOT NULL,
    refresh_token_hash  TEXT NOT NULL UNIQUE,
    refresh_expires_at  TEXT NOT NULL,
    created_at          TEXT NOT NULL,
    last_used_at        TEXT
) STRICT;
CREATE INDEX oauth_grants_user ON oauth_grants (household_id, user_id);
