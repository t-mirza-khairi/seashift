-- Persetujuan menimpa Kapal dan Rute di `trips`, jadi keadaan saat Kasus dibuka disimpan di sini.
ALTER TABLE case_trips
    ADD COLUMN original_vessel_id uuid,
    ADD COLUMN original_route_id uuid,
    ADD COLUMN affected_reasons jsonb,
    ADD FOREIGN KEY (operator_id, original_vessel_id) REFERENCES vessels (operator_id, id),
    ADD FOREIGN KEY (operator_id, original_route_id) REFERENCES routes (operator_id, id);

-- Trip yang belum diputuskan masih memakai Kapal dan Rute asalnya.
UPDATE case_trips ct
SET original_vessel_id = t.vessel_id, original_route_id = t.route_id
FROM trips t
WHERE t.operator_id = ct.operator_id AND t.id = ct.trip_id
  AND ct.active AND ct.decision_option_id IS NULL;
