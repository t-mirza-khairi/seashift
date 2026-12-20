CREATE TABLE operators (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name text NOT NULL CHECK (name <> ''),
    invite_token_hash text UNIQUE,
    invite_expires_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK ((invite_token_hash IS NULL) = (invite_expires_at IS
NULL))
);

CREATE TABLE users (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    email text NOT NULL UNIQUE CHECK (email <> '' AND email = 
lower(email)),
    password_hash text NOT NULL,
    role text NOT NULL CHECK(role IN ('owner', 'admin_ops'))
);