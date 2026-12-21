# Seashift

Agen AI untuk menjadwalkan ulang trip bahari saat cuaca buruk (Tech League 2026, GDGoC IPB).

## Code ownership: who writes which code

The team must be able to explain core code line by line in the Final Q&A (Penguasaan Teknis 25%, code ownership). Before writing any code, classify every file or function into one of two classes and say which class it is.

### Core: the team types it by hand

Do **not** write core code to files. Give it in chat with a line-by-line explanation so a team member types it manually. Only write it yourself when the team explicitly says so ("kamu saja yang tulis").

Core code:

- agent loop: tool calling, argument validation, step limit, falling back to Perlu Penanganan Manual
- agent tools: `find_affected_trips`, `find_weather_window`, `check_spare_vessels`, `list_alternative_routes`, `simulate_cash`, `read_notice`
- Kasus lifecycle and the approval gate (locked amounts, Owner vs Admin Ops)
- tenant isolation (every query scoped by Operator)
- handling a new Pemicu while a Kasus is open
- Tautan Opsi tokens, Tenggat Jawaban, Pilihan Bawaan
- parsing BMKG data
- database schema
- the agent's system prompt

### Boilerplate: AI may write it, after asking

You may write boilerplate directly, but ask first, and state plainly that it is most likely not asked by the judges and is only boilerplate.

Boilerplate: Cargo/Docker/Vite/tsconfig config, axum server and router wiring, env config, error-to-HTTP plumbing, serde DTOs, password-hashing library calls, scheduler wrapper, CSV import glue, seed scripts. React UI components are decided per case with the team's React and design members.

### Labels on GitHub issues

When splitting work into issues, label every issue with exactly one of:

- `ketik-manual`: core code; the AI gives the code in chat and the team types it.
- `ai-tulis`: boilerplate; the AI may write it after asking.

An issue that mixes both is split into two issues.

## Branches

- Create every new branch from the latest `dev`, never from `main`: `git fetch origin && git switch -c feat/<name> origin/dev`.
- Name every new branch `feat/<name>`, with `<name>` in short kebab-case, for example `feat/agent-loop`.
- Open pull requests into `dev`.

## Agent skills

### Issue tracker

Issues live in GitHub Issues for `t-mirza-khairi/seashift`, via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

## Code & Technical Explanations

- Mulai dari gambaran besar atau alur (1–2 baris / diagram singkat) sebelum merinci item.
- Dilarang menaruh raw signature, decorator (`#[derive(...)]`), atau parameter panjang di dalam paragraf. Sebut nama simbolnya saja.
- Jika menjelaskan ≥ 3 struct/fungsi/konsep, wajib pakai tabel ringkas (maks 1 kalimat pendek per sel).
- 1 kalimat = 1 ide. Hindari penjelasan bertumpuk di dalam tanda kurung `(...)`.
- Jangan pakai emoji dekoratif (`🎯`, `🚀`) sebagai bullet.
- Beri ringkasan dulu; tampilkan detail field/kode hanya jika diminta.
