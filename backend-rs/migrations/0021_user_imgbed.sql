-- Per-user image-host override. Instance config ([Imgbed]/IMGBED_*) remains
-- the fallback; a row here wins while enabled.
CREATE TABLE user_imgbed (
    user_id           UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    provider          TEXT NOT NULL,
    enabled           BOOLEAN NOT NULL DEFAULT TRUE,
    config            JSONB NOT NULL,
    updated_timestamp BIGINT NOT NULL
);
