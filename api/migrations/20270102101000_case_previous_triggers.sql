-- `cases.trigger_id` hanya menunjuk Pemicu terakhir. Pemicu yang digantikannya dicatat di sini,
-- karena badai atau Maklumat lama bisa saja masih berlaku.
CREATE TABLE case_previous_triggers
(
    operator_id uuid NOT NULL REFERENCES operators (id),
    case_id uuid NOT NULL,
    trigger_id uuid NOT NULL,
    PRIMARY KEY (operator_id, case_id, trigger_id),
    FOREIGN KEY (operator_id, case_id) REFERENCES cases (operator_id, id) ON DELETE CASCADE,
    FOREIGN KEY (operator_id, trigger_id) REFERENCES triggers (operator_id, id) ON DELETE CASCADE
);
