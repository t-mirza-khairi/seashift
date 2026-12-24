ALTER TABLE users
    ADD COLUMN google_sub text UNIQUE,
    ALTER COLUMN password_hash DROP NOT NULL,
    ADD CONSTRAINT users_auth_method_check
        CHECK (password_hash IS NOT NULL OR google_sub IS NOT NULL);
        