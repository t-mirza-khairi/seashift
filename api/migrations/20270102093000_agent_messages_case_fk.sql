-- Agen yang masih bekerja saat Operator demo di-reset tidak boleh menulis ke Kasus yang sudah dihapus.
-- Baris yatim dari reset sebelumnya dibuang dulu supaya foreign key bisa dipasang.
DELETE FROM agent_messages m
WHERE NOT EXISTS (
    SELECT 1 FROM cases c WHERE c.operator_id = m.operator_id AND c.id = m.case_id
);

ALTER TABLE agent_messages
    ADD FOREIGN KEY (operator_id, case_id) REFERENCES cases (operator_id, id);
