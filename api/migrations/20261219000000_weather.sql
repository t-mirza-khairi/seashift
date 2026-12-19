CREATE TABLE weather_snapshots (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    fetched_at timestamptz NOT NULL DEFAULT now(),
    ok boolean NOT NULL,
    raw jsonb NOT NULL
);

CREATE TABLE weather_warnings (
    snapshot_id uuid NOT NULL REFERENCES weather_snapshots (id) ON DELETE CASCADE,
    sea_area_name text NOT NULL CHECK (sea_area_name <> ''),
    category text NOT NULL CHECK (category IN ('sedang', 'tinggi', 'sangat_tinggi', 'ekstrem')),
    wave_max_m numeric(3,1) NOT NULL,
    valid_from timestamptz NOT NULL,
    valid_until timestamptz NOT NULL,
    CHECK ( valid_from < valid_until )
);

CREATE INDEX weather_warnings_snapshot_id ON weather_warnings (snapshot_id);