-- Cross-instance rebuild: short-lived, single-use tokens. The plaintext token
-- is returned once; only its SHA-256 is stored. Scopes are fixed at creation
-- (JSONB, see src/rebuild/mod.rs) and cannot be widened by the caller later.
CREATE TABLE rebuild_tokens (
    id                UUID PRIMARY KEY,
    token_hash        TEXT   NOT NULL UNIQUE,
    scopes            JSONB  NOT NULL,
    expires_at        BIGINT NOT NULL,
    used_at           BIGINT,
    created_by        UUID   NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_timestamp BIGINT NOT NULL
);
CREATE INDEX idx_rebuild_tokens_expires ON rebuild_tokens (expires_at);
