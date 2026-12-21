---
name: ketik-manual
description: Pandu tim mengetik kode inti sendiri, potongan demi potongan dengan penjelasan baris per baris. Use when working an issue labelled `ketik-manual`, or when the user asks for core code (see AGENTS.md) to type by hand.
argument-hint: "[nomor issue]"
---

Issue: $ARGUMENTS

Ini kode inti (label `ketik-manual`). Kode diberikan di chat dan tim mengetiknya sendiri. File kode tidak diubah, kecuali tim bilang "kamu saja yang tulis". Semua jawaban pakai Bahasa Indonesia.

## Sebelum kasih kode

1. Baca issue-nya (`gh issue view <nomor>`), kode yang sudah ada di repo, `GLOSSARY.md`, dan ADR terkait di `docs/adr/`. Ikuti pola dan penamaan yang sudah dipakai.
2. Jelaskan rancangannya dalam 3–5 kalimat: apa yang dibangun, di file mana, dan kenapa bentuknya begitu. Kalau ada pilihan desain, sebut alternatifnya dan alasan tidak memilihnya. Berhenti di sini sampai tim setuju.

## Setelah tim setuju

3. Kasih kodenya per potongan kecil (satu fungsi atau satu blok, maksimal ±30 baris), urut sesuai urutan mengetik. Tulis path file-nya di atas tiap potongan.
4. Di bawah tiap potongan, jelaskan baris demi baris dengan bahasa sederhana: apa yang dikerjakan baris itu dan **kenapa** perlu ada. Tandai dengan 🎯 baris yang paling mungkin ditanya juri.
5. Standar kode:
   - kecil dan lengkap, hanya yang dibutuhkan issue ini;
   - error ditangani dan diteruskan dengan `?` atau tipe error proyek, bukan `unwrap()`;
   - setiap query di-scope per Operator;
   - input dari luar divalidasi di batas sistem.
6. Kasih test yang gagal dulu (red). Tim mengetik implementasinya sampai test lulus (green).
7. Setiap kali selesai memberi satu potongan, berhenti dan tunggu tim bilang "lanjut".

## Penutup

Setelah potongan terakhir, tutup dengan:

- cara menjalankan test atau mengecek hasilnya;
- 3 pertanyaan yang mungkin diajukan juri, beserta jawaban singkatnya;
- edge case yang belum ditangani.
