CREATE TABLE sea_areas (
    code text PRIMARY KEY CHECK (code <> ''),
    name text NOT NULL UNIQUE CHECK (name <> '')
);

INSERT INTO sea_areas (code, name) VALUES ('P.A.04', 'Perairan Sabang Banda Aceh');

CREATE TABLE vessels (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators
    (id),
    name text NOT NULL CHECK (name <> ''),
    vessel_type text NOT NULL CHECK (vessel_type IN ('open_deck', 'cabin', 'speedboat')),
    capacity int NOT NULL CHECK (capacity > 0),
    max_wave_m numeric(4,2) NOT NULL CHECK (max_wave_m >= 0),
    UNIQUE (operator_id, id)
);

CREATE TABLE destinations (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    name text NOT NULL CHECK (name <> ''),
    sea_area_code text NOT NULL REFERENCES sea_areas (code)
);

CREATE TABLE routes (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    name text NOT NULL CHECK (name <> ''),
    destination_ids uuid[] NOT NULL CHECK (cardinality(destination_ids) > 0),
    extra_cost bigint NOT NULL DEFAULT 0 CHECK (extra_cost >= 0),
    UNIQUE (operator_id, id)
);

CREATE TABLE trips (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    route_id uuid NOT NULL,
    vessel_id uuid NOT NULL,
    departure_at timestamptz NOT NULL,
    status text NOT NULL DEFAULT 'scheduled' CHECK (status IN ('scheduled', 'postponed', 'cancelled')),
    UNIQUE (operator_id, id),
    FOREIGN KEY (operator_id, route_id) REFERENCES routes (operator_id, id),
    FOREIGN KEY (operator_id, vessel_id) REFERENCES vessels (operator_id, id)
);

CREATE TABLE vendor_costs (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    trip_id uuid NOT NULL,
    name text NOT NULL CHECK (name <> ''),
    amount bigint NOT NULL CHECK (amount >= 0),
    refundable boolean NOT NULL,
    FOREIGN KEY (operator_id, trip_id) REFERENCES trips (operator_id, id) ON DELETE CASCADE
);

CREATE TABLE participants (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    trip_id uuid NOT NULL,
    name text NOT NULL CHECK (name <> ''),
    whatsapp text NOT NULL CHECK (whatsapp ~ '^62[0-9]{8,13}$'),
    amount_paid bigint NOT NULL CHECK (amount_paid >= 0),
    return_date date,
    FOREIGN KEY (operator_id, trip_id) REFERENCES trips (operator_id, id)
);

CREATE TABLE cancellation_policies (
    operator_id uuid PRIMARY KEY REFERENCES operators (id),
    weather_refund_pct int NOT NULL DEFAULT 100 CHECK (weather_refund_pct BETWEEN 0 AND 100),
    voucher_value_pct int NOT NULL DEFAULT 110 CHECK (voucher_value_pct >= 0),
    voucher_valid_days int NOT NULL DEFAULT 180 CHECK (voucher_valid_days > 0),
    cancel_default_choice text NOT NULL DEFAULT 'voucher' CHECK (cancel_default_choice IN ('voucher', 'refund'))
);

INSERT INTO cancellation_policies (operator_id) SELECT id FROM operators;