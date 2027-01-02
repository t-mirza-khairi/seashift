# Arsitektur Agen AI dan Tool Calling Seashift

Dokumen ini menjelaskan cara kerja mesin agen di `api/src/agent/mod.rs`, alur *tool calling*, isolasi `Operator`, penyimpanan sesi tahan restart, dan pengaman menuju `NeedsManualHandling`.

## 1. Arsitektur Komponen

```mermaid
flowchart LR
    Trigger["Pemicu: BMKG / Maklumat / Simulasi Badai"] --> Runner["run_agent (operator_id, case_id)"]

    subgraph Loop["Mesin Agen (api/src/agent/mod.rs)"]
        Runner --> Prompt["Sisipkan SYSTEM_PROMPT + riwayat"]
        Prompt --> LlmTrait["trait LlmClient"]
        LlmTrait --> Validator["validate_tool_args"]
        Validator -->|"Valid"| ToolTrait["trait ToolExecutor"]
        Validator -->|"Tidak valid"| ErrResult["Hasil tool: error JSON"]
        ToolTrait --> Guard["Cek batas 15 langkah & 3 error berulang"]
        ErrResult --> Guard
        Guard -->|"Lanjut"| Prompt
    end

    LlmTrait -.->|"Produksi"| DeepSeek["DeepSeekClient (deepseek-flash)"]
    LlmTrait -.->|"Tes"| Scripted["ScriptedLlm (skrip tiruan)"]

    ToolTrait --> Tools["7 Tools Tetap (query scoped operator_id)"]
    Runner <--> DB[("Postgres: agent_messages")]
    DB --> SSE["SSE Reasoning Trace (#23)"]

    Guard -->|"Selesai"| Done["RunOutcome::Done"]
    Guard -->|"Gagal / batas habis"| Manual["RunOutcome::NeedsManualHandling"]
```

## 2. Alur Tool Calling (Sequence Diagram)

```mermaid
sequenceDiagram
    actor Trigger as Pemanggil (Kasus / Penolakan Owner)
    participant Agent as run_agent
    participant DB as Postgres (agent_messages)
    participant LLM as LlmClient (DeepSeek / Scripted)
    participant Val as validate_tool_args
    participant Tool as ToolExecutor (7 Tools)

    Trigger->>Agent: run_agent(operator_id, case_id, prompt)
    Agent->>DB: Muat riwayat (WHERE operator_id & case_id ORDER BY seq)
    DB-->>Agent: Riwayat sebelumnya (jika lanjut pasca-restart)
    Agent->>DB: Simpan pesan user baru (seq + 1)

    loop Maksimal 15 langkah (MAX_STEPS)
        Agent->>LLM: chat(SYSTEM_PROMPT + riwayat, 7 tool_definitions)
        alt Gagal panggil LLM
            LLM-->>Agent: Err(alasan)
            Note over Agent: Jeda 2 detik, lalu 5 detik. Kegagalan ketiga berturut-turut menghentikan agen
        else Balasan teks akhir (tool_calls kosong)
            LLM-->>Agent: LlmResponse(content, [])
            Agent->>DB: Simpan pesan assistant
            Agent-->>Trigger: RunOutcome::Done
        else Balasan berisi tool_calls
            LLM-->>Agent: LlmResponse(alasan 1 kalimat, tool_calls)
            Agent->>DB: Simpan pesan assistant
            loop Setiap tool_call
                Agent->>Val: validate_tool_args(name, args)
                alt Argumen tidak valid
                    Val-->>Agent: Err(alasan)
                    Note over Agent: Tool tidak dieksekusi, consecutive_errors += 1
                    Agent->>DB: Simpan pesan tool (output: error JSON)
                else Argumen valid
                    Val-->>Agent: Ok
                    Agent->>Tool: execute(operator_id, case_id, name, args)
                    Tool-->>Agent: ToolOutput(output, args_summary, result_summary)
                    Note over Agent: consecutive_errors = 0 (jika Ok)
                    Agent->>DB: Simpan pesan tool (output + ringkasan + reason)
                end
            end
        end
        alt consecutive_errors >= 3, LLM gagal 3 kali, atau langkah > 15
            Agent-->>Trigger: RunOutcome::NeedsManualHandling
        end
    end
```

## 3. Ringkasan Batas Pengaman

| Pengaman | Mekanisme | Tujuan |
|---|---|---|
| Sumber angka | `SYSTEM_PROMPT` mewajibkan semua angka berasal dari hasil tool. | Mencegah halusinasi tinggi gelombang, refund, dan Simulasi Kas. |
| Isolasi tenant | `operator_id` disuntikkan oleh kode ke `ToolExecutor` dan query DB, bukan argumen LLM. | Mencegah agen membaca atau mengubah data milik `Operator` lain. |
| Validasi batas sistem | `validate_tool_args` memeriksa nama tool, UUID, tanggal, dan rentang nilai sebelum eksekusi. | Argumen rusak tidak pernah menyentuh query atau logika bisnis. |
| Anti loop tak terbatas | Batas 15 langkah dan 3 error berturut-turut mengembalikan `NeedsManualHandling`. | Melindungi biaya token dan menyerahkan kasus buntu ke manusia. |
| Tahan restart | Setiap pesan langsung disimpan ke `agent_messages` dan dimuat ulang saat `run_agent` dipanggil lagi. | Sesi Kasus tetap utuh meski server restart saat menunggu persetujuan Owner. |
| Trace SSE ramah manusia | Pesan `role = tool` menyimpan `args_summary`, `result_summary`, dan 1 kalimat `reason`. | Panel reasoning trace tidak pernah mengirim rantai pikir mentah model. |
