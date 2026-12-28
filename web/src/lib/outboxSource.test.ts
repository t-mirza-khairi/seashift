import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "./api/client";
import type { CaseDetail, CaseSummary, DataResult } from "./api/cases";
import { loadOutbox, markSent, resetLocalSent, type OutboxDeps } from "./outboxSource";
import type { OutboxMessage } from "./types/followup";

const message = (id: string, over: Partial<OutboxMessage> = {}): OutboxMessage => ({
  id,
  participant_name: "Peserta " + id,
  kind: "initial",
  body: "Halo",
  wa_url: "https://wa.me/62812",
  sent_at: null,
  ...over,
});

const summary = (id: string, status: CaseSummary["status"]): CaseSummary => ({
  id,
  status,
  trigger_kind: "storm_simulation",
  trip_count: 1,
  created_at: "2026-12-26T01:00:00Z",
});

const detail = (id: string, messages: OutboxMessage[]): CaseDetail => ({
  id,
  status: "awaiting_responses",
  response_deadline: null,
  trips: [],
  messages,
});

const missing = () => new ApiError(404, "not_found", "x");

function deps(over: Partial<OutboxDeps> = {}): OutboxDeps {
  return {
    fetchOutbox: vi.fn(async () => { throw missing(); }),
    markOutboxSent: vi.fn(async () => { throw missing(); }),
    listCases: vi.fn(async (): Promise<DataResult<CaseSummary[]>> => ({
      data: [summary("a", "awaiting_responses"), summary("b", "submitted"), summary("c", "done")],
      source: "mock",
    })),
    getCaseDetail: vi.fn(async (id: string): Promise<DataResult<CaseDetail>> => ({
      data: detail(id, [message(id + "-1")]),
      source: "mock",
    })),
    ...over,
  };
}

beforeEach(() => resetLocalSent());

describe("loadOutbox", () => {
  it("memakai /api/outbox bila endpoint tersedia", async () => {
    const d = deps({ fetchOutbox: vi.fn(async () => [message("x")]) });
    const res = await loadOutbox(d);
    expect(res).toEqual({ messages: [message("x")], source: "api", fromCases: false });
    expect(d.listCases).not.toHaveBeenCalled();
  });

  it("bila /api/outbox belum ada, mengambil pesan dari Kasus yang sudah disetujui", async () => {
    const d = deps();
    const res = await loadOutbox(d);
    expect(res.messages.map(m => m.id)).toEqual(["a-1", "c-1"]);
    expect(res.source).toBe("mock");
    expect(res.fromCases).toBe(true);
    expect(d.getCaseDetail).not.toHaveBeenCalledWith("b", undefined);
  });

  it("sumbernya api bila daftar dan detail Kasus datang dari server", async () => {
    const d = deps({
      listCases: vi.fn(async () => ({ data: [summary("a", "awaiting_responses")], source: "api" as const })),
      getCaseDetail: vi.fn(async (id: string) => ({ data: detail(id, [message("a-1")]), source: "api" as const })),
    });
    expect((await loadOutbox(d)).source).toBe("api");
  });

  it("meneruskan error selain endpoint belum ada", async () => {
    const d = deps({ fetchOutbox: vi.fn(async () => { throw new ApiError(500, "server", "Server error"); }) });
    await expect(loadOutbox(d)).rejects.toMatchObject({ status: 500 });
  });
});

describe("markSent", () => {
  it("memanggil server bila endpoint tersedia", async () => {
    const d = deps({ markOutboxSent: vi.fn(async () => undefined) });
    await markSent(d, "a-1", "api");
    expect(d.markOutboxSent).toHaveBeenCalledWith("a-1");
  });

  it("pada data simulasi, menandai terkirim di browser lalu terbaca saat dimuat ulang", async () => {
    const d = deps();
    await markSent(d, "a-1", "mock");
    const res = await loadOutbox(d);
    expect(res.messages.find(m => m.id === "a-1")?.sent_at).not.toBeNull();
    expect(res.messages.find(m => m.id === "c-1")?.sent_at).toBeNull();
  });

  it("pada data server tanpa endpoint, tidak berpura-pura berhasil", async () => {
    const d = deps();
    await expect(markSent(d, "a-1", "api")).rejects.toMatchObject({ status: 404 });
  });
});
