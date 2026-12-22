CREATE TABLE sailing_notices
(
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    file_path   text NOT NULL CHECK ( file_path <> '' ),
    status text NOT NULL DEFAULT 'read' CHECK (status IN ('read', 'confirmed')),
    closed_destination_ids uuid[] NOT NULL DEFAULT '{}',
    closed_vessel_types text[] NOT NULL DEFAULT '{}',
    valid_from timestamptz NOT NULL,
    valid_until timestamptz NOT NULL,
    confidence TEXT NOT NULL CHECK ( confidence IN ('low', 'high') ),
    confirmed_by uuid REFERENCES users (id),
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (operator_id, id),
    CHECK ( valid_from < valid_until ),
    CHECK ( cardinality(closed_destination_ids) > 0 OR cardinality(closed_vessel_types) > 0),
    CHECK ( closed_vessel_types <@ ARRAY['open_deck', 'cabin', 'speedboat']::text[]),
    CHECK ((status = 'confirmed') = (confirmed_by IS NOT NULL))
);