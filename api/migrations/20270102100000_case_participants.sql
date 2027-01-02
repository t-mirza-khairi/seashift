-- Peserta yang masih ikut Trip di sebuah Kasus. Peserta yang sudah memilih refund atau Voucher di
-- Kasus lain dianggap keluar, jadi tidak dihitung, tidak diberi tautan, dan tidak dibayar dua kali.
-- Pilihan di Kasus itu sendiri tidak mengeluarkan Peserta dari daftarnya.
CREATE VIEW case_participants AS
SELECT ct.operator_id, ct.case_id, ct.trip_id,
       p.id AS participant_id, p.name, p.whatsapp, p.amount_paid, p.return_date
FROM case_trips ct
JOIN participants p ON p.operator_id = ct.operator_id AND p.trip_id = ct.trip_id
WHERE ct.active
  AND NOT EXISTS (
      SELECT 1 FROM option_links l
      WHERE l.operator_id = p.operator_id
        AND l.participant_id = p.id
        AND l.case_id <> ct.case_id
        AND l.choice IN ('refund', 'voucher')
  );
