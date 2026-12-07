-- Encrypt per-user image-host configs at rest. New rows store the AEAD
-- ciphertext; the legacy plaintext JSONB column stays for compatibility.
ALTER TABLE user_imgbed ADD COLUMN config_cipher BYTEA;
ALTER TABLE user_imgbed ADD COLUMN salt BYTEA;
ALTER TABLE user_imgbed ADD COLUMN nonce BYTEA;
ALTER TABLE user_imgbed ADD COLUMN key_version INT NOT NULL DEFAULT 1;
