-- Instance-wide settings edited by app admins (role 2) at runtime.
-- Values are JSONB so new keys do not need a migration each time; the first
-- consumer is `disable_signup` (admin override of CONFIG_DISABLE_SIGNUP).
CREATE TABLE app_settings (
    key               TEXT PRIMARY KEY,
    value             JSONB NOT NULL,
    updated_timestamp BIGINT NOT NULL
);
