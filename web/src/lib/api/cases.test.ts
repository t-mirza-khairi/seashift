import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "./client";
import { approveCase, listCases, rejectCase, submitCase } from "./cases";

function jsonResponse(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

describe("cases approval API client (issue #24 / #31)", () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it("submitCase memanggil POST /api/cases/{id}/submit dan meneruskan error backend tanpa fallback mock", async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse(200, { status: "submitted" }))
      .mockResolvedValueOnce(
        jsonResponse(409, {
          error: {
            code: "case_not_submittable",
            message: "setiap Trip di Kasus wajib punya Opsi Trip",
          },
        }),
      );
    vi.stubGlobal("fetch", fetchMock);
    vi.stubGlobal("window", globalThis);

    const ok = await submitCase("case-123");
    expect(ok).toEqual({ data: { status: "submitted" }, source: "api" });
    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      "/api/cases/case-123/submit",
      expect.objectContaining({ method: "POST" }),
    );

    await expect(submitCase("case-123")).rejects.toMatchObject({
      status: 409,
      code: "case_not_submittable",
    });
  });

  it("approveCase mengirim payload ketat tanpa field asing dan meneruskan 403 owner_only", async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse(200, { status: "awaiting_responses" }))
      .mockResolvedValueOnce(
        jsonResponse(403, {
          error: {
            code: "owner_only",
            message: "hanya Owner yang bisa menyetujui atau menolak Kasus",
          },
        }),
      );
    vi.stubGlobal("fetch", fetchMock);
    vi.stubGlobal("window", globalThis);

    const dirtyPayload = {
      decisions: [
        {
          trip_id: "trip-1",
          trip_option_id: "opt-1",
          refund_amount: 999999,
        } as unknown as { trip_id: string; trip_option_id: string },
      ],
      response_deadline: "2099-01-01T00:00:00Z",
      message_template: "   ",
      refund_amount: 999999,
    } as unknown as Parameters<typeof approveCase>[1];

    const res = await approveCase("case-123", dirtyPayload);
    expect(res).toEqual({ data: { status: "awaiting_responses" }, source: "api" });

    const sentInit = fetchMock.mock.calls[0][1] as RequestInit;
    expect(JSON.parse(String(sentInit.body))).toEqual({
      decisions: [{ trip_id: "trip-1", trip_option_id: "opt-1" }],
      response_deadline: "2099-01-01T00:00:00Z",
    });

    await expect(approveCase("case-123", dirtyPayload)).rejects.toBeInstanceOf(
      ApiError,
    );
  });

  it("rejectCase mengirim note yang di-trim dan mengembalikan status terbaru dari backend", async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse(200, { status: "needs_manual_handling" }));
    vi.stubGlobal("fetch", fetchMock);
    vi.stubGlobal("window", globalThis);

    const res = await rejectCase("case-123", { note: "  Masih belum cocok  " });
    expect(res).toEqual({
      data: { status: "needs_manual_handling" },
      source: "api",
    });
    const sentInit = fetchMock.mock.calls[0][1] as RequestInit;
    expect(JSON.parse(String(sentInit.body))).toEqual({
      note: "Masih belum cocok",
    });
  });

  it("listCases hanya fallback ke mock bila route belum terpasang (404 non-JSON), bukan pada 401", async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(new Response("", { status: 404 }))
      .mockResolvedValueOnce(
        jsonResponse(401, {
          error: { code: "unauthorized", message: "Silakan masuk" },
        }),
      );
    vi.stubGlobal("fetch", fetchMock);
    vi.stubGlobal("window", globalThis);

    const fallback = await listCases();
    expect(fallback.source).toBe("mock");
    expect(fallback.data.length).toBeGreaterThan(0);

    await expect(listCases()).rejects.toMatchObject({
      status: 401,
      code: "unauthorized",
    });
  });
});
