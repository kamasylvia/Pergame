-- Rebuild tokens carry the target instance identity they were issued for.
-- Older rows (none should exist outside development) get an empty marker.
ALTER TABLE rebuild_tokens ADD COLUMN instance_id TEXT NOT NULL DEFAULT '';
