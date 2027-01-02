-- Naik setiap kata sandi atau email berubah; sesi yang membawa versi lama ditolak.
ALTER TABLE users
    ADD COLUMN session_version integer NOT NULL DEFAULT 1;
