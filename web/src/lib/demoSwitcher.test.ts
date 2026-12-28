import { describe, expect, it } from "vitest";
import {
  DEFAULT_DEMO_OPTION_TOKEN,
  collectDemoParticipantLinks,
  extractOptionToken,
  isDemoSession,
  resolveParticipantTarget,
} from "./demoSwitcher";
import type { AuthSession } from "./api/auth";
import type { OutboxMessage } from "./types/followup";

function makeSession(isDemo?: boolean): AuthSession {
  return {
    user: { id: "u1", email: "owner@demo.seashift.test", role: "owner" },
    operator: { id: "op1", name: "Demo Sabang Trip", is_demo: isDemo },
  };
}

function makeMessage(overrides: Partial<OutboxMessage> = {}): OutboxMessage {
  return {
    id: "m1",
    participant_name: "Rina Putri",
    kind: "initial",
    wa_url: "https://wa.me/6280000000001?text=Halo",
    body: "Halo Rina,\n\nSampaikan pilihan Anda:\nhttps://seashift.id/opsi/abc123def456",
    sent_at: null,
    ...overrides,
  };
}

describe("isDemoSession", () => {
  it("hanya aktif bila operator.is_demo bernilai true", () => {
    expect(isDemoSession(makeSession(true))).toBe(true);
    expect(isDemoSession(makeSession(false))).toBe(false);
    expect(isDemoSession(makeSession(undefined))).toBe(false);
    expect(isDemoSession(null)).toBe(false);
    expect(isDemoSession(undefined)).toBe(false);
  });
});

describe("extractOptionToken", () => {
  it("mengambil token dari tautan /opsi/{token} di isi pesan Outbox", () => {
    expect(
      extractOptionToken("Silakan pilih di http://localhost:5173/opsi/9f8e7d6c5b4a sebelum besok."),
    ).toBe("9f8e7d6c5b4a");
    expect(extractOptionToken("https://seashift.id/opsi/demo-ganti-kapal?utm=1")).toBe(
      "demo-ganti-kapal",
    );
  });

  it("mengembalikan null bila pesan tidak memuat Tautan Opsi", () => {
    expect(extractOptionToken("Halo, trip dibatalkan.")).toBeNull();
    expect(extractOptionToken("https://seashift.id/opsi/")).toBeNull();
  });
});

describe("collectDemoParticipantLinks & resolveParticipantTarget", () => {
  it("mengambil tautan Peserta nyata, menghapus duplikat pengingat, dan membedakan nama sama beda Kasus", () => {
    const messages = [
      makeMessage({
        id: "m1",
        participant_name: "Rina Putri",
        kind: "initial",
        body: "https://seashift.id/opsi/tokenrina",
      }),
      makeMessage({
        id: "m2",
        participant_name: "Rina Putri",
        kind: "reminder",
        body: "Pengingat: https://seashift.id/opsi/tokenrina",
      }),
      makeMessage({
        id: "m3",
        participant_name: "Rina Putri",
        kind: "initial",
        body: "https://seashift.id/opsi/tokenrina2",
      }),
      makeMessage({
        id: "m4",
        participant_name: "Budi Santoso",
        kind: "initial",
        body: "https://seashift.id/opsi/tokenbudi",
      }),
      makeMessage({
        id: "m5",
        participant_name: "Tanpa Link",
        body: "Tidak ada tautan di sini",
      }),
    ];

    const links = collectDemoParticipantLinks(messages);
    expect(links).toEqual([
      { participantName: "Rina Putri", token: "tokenrina" },
      { participantName: "Rina Putri (2)", token: "tokenrina2" },
      { participantName: "Budi Santoso", token: "tokenbudi" },
    ]);

    const target = resolveParticipantTarget(messages);
    expect(target).toEqual({
      token: "tokenrina",
      isPreview: false,
      links,
    });
  });

  it("jatuh ke pratinjau demo-ganti-kapal bila belum ada pesan Outbox", () => {
    expect(resolveParticipantTarget([])).toEqual({
      token: DEFAULT_DEMO_OPTION_TOKEN,
      isPreview: true,
      links: [],
    });
  });
});
