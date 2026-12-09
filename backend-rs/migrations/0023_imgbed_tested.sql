-- Gate image-host transfers behind a successful test upload: Test writes the
-- timestamp, transfers require it. Save/Delete clear it (config changed).
ALTER TABLE user_imgbed ADD COLUMN tested_timestamp BIGINT;
