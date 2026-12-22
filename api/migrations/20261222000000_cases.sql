CREATE TABLE triggers
(
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    kind text NOT NULL CHECK (kind IN ('bmkg_warning', 'sailing_notice', 'storm_simulation')),
    snapshot_id uuid REFERENCES weather_snapshots (id),
    notice_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (operator_id, id),
    FOREIGN KEY (operator_id, notice_id) REFERENCES sailing_notices (operator_id, id),
    CHECK (
        (kind = 'bmkg_warning' AND snapshot_id IS NOT NULL AND notice_id IS NULL) OR
        (kind = 'sailing_notice' AND notice_id IS NOT NULL AND snapshot_id IS NULL) OR
        (kind = 'storm_simulation' AND snapshot_id IS NULL AND notice_id IS NULL)
    )
);

CREATE UNIQUE INDEX triggers_one_per_snapshot_operator
ON triggers (operator_id, snapshot_id)
WHERE snapshot_id IS NOT NULL;

CREATE TABLE cases
(
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    trigger_id uuid NOT NULL,
    status text NOT NULL DEFAULT 'draft' CHECK (status IN (
    'draft', 'submitted', 'approved', 'awaiting_responses',
    'done', 'rejected', 'needs_manual_handling'
    )),
    rejection_count int NOT NULL DEFAULT 0 CHECK (rejection_count >= 0),
    rejection_note text,
    response_deadline timestamptz,
    submitted_by uuid REFERENCES users (id),
    approved_by uuid REFERENCES users (id),
    approved_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (operator_id, id),
    UNIQUE (operator_id, trigger_id),
    FOREIGN KEY (operator_id, trigger_id) REFERENCES triggers (operator_id, id)
);

CREATE TABLE case_trips
(
    case_id uuid NOT NULL,
    trip_id uuid NOT NULL,
    operator_id uuid NOT NULL REFERENCES operators (id),
    active boolean NOT NULL DEFAULT true,
    decision_option_id uuid,
    decided_by uuid REFERENCES users (id),
    decided_at timestamptz,
    PRIMARY KEY (case_id, trip_id),
    FOREIGN KEY (operator_id, case_id) REFERENCES cases (operator_id, id),
    FOREIGN KEY (operator_id, trip_id) REFERENCES trips (operator_id, id)
);

CREATE UNIQUE INDEX case_trips_one_active_per_trip
ON case_trips (trip_id)
WHERE active;
