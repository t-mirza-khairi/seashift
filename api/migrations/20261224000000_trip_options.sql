CREATE TABLE trip_options (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    case_id uuid NOT NULL,
    trip_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('postpone', 'swap_vessel', 'reroute', 'cancel')),
    new_departure_at timestamptz,
    new_vessel_id uuid,
    new_route_id uuid,
    cash_simulation jsonb NOT NULL,
    summary text NOT NULL CHECK (summary <> ''),
    UNIQUE (operator_id, id),
    FOREIGN KEY (operator_id, case_id) REFERENCES cases (operator_id, id),
    FOREIGN KEY (operator_id, trip_id) REFERENCES trips (operator_id, id),
    FOREIGN KEY (case_id, trip_id) REFERENCES case_trips (case_id, trip_id),
    FOREIGN KEY (operator_id, new_vessel_id) REFERENCES vessels (operator_id, id),
    FOREIGN KEY (operator_id, new_route_id) REFERENCES routes (operator_id, id),
    CHECK (
        (kind = 'postpone' AND new_departure_at IS NOT NULL AND new_vessel_id IS NULL AND new_route_id IS NULL) OR
        (kind = 'swap_vessel' AND new_vessel_id IS NOT NULL AND new_departure_at IS NULL AND new_route_id IS NULL) OR
        (kind = 'reroute' AND new_route_id IS NOT NULL AND new_departure_at IS NULL AND new_vessel_id IS NULL) OR
        (kind = 'cancel' AND new_departure_at IS NULL AND new_vessel_id IS NULL AND new_route_id IS NULL)
    )
);

CREATE INDEX trip_options_operator_case_trip
ON trip_options (operator_id, case_id, trip_id);

ALTER TABLE case_trips
    ADD CONSTRAINT case_trips_decision_option_fk
    FOREIGN KEY (operator_id, decision_option_id)
    REFERENCES trip_options (operator_id, id);
