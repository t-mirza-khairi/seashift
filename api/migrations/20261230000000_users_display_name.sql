ALTER TABLE users
    ADD COLUMN display_name text
        CHECK (char_length(display_name) BETWEEN 1 AND 80);
