import { ApiError, apiRequest } from "./client";

export type CaseStatus =
  | "draft"
  | "submitted"
  | "approved"
  | "awaiting_responses"
  | "done"
  | "rejected"
  | "needs_manual_handling";

export type TriggerKind =
  | "bmkg_warning"
  | "sailing_notice"
  | "storm_simulation";

export type TripOptionKind = "postpone" | "swap_vessel" | "reroute" | "cancel";

export interface CaseSummary {
  id: string;
  status: CaseStatus;
  trigger_kind: TriggerKind;
  trip_count: number;
  created_at: string;
}

export interface CashScenario {
  held: number;
  out: number;
  vendor_lost: number;
}

export interface CashSimulation {
  all_join: CashScenario;
  all_refund: CashScenario;
  mixed: CashScenario;
}

export interface TripOption {
  id: string;
  kind: TripOptionKind;
  summary: string;
  new_departure_at: string | null;
  new_vessel_id: string | null;
  new_route_id: string | null;
  cash_simulation: CashSimulation;
}

export interface CaseTripDetail {
  trip_id: string;
  departure_at: string;
  options: TripOption[];
  decision: string | null;
}

export interface OutboxMessage {
  id: string;
  participant_name: string;
  kind: "initial" | "reminder";
  body: string;
  wa_url: string;
  sent_at: string | null;
}

export interface CaseDetail {
  id: string;
  status: CaseStatus;
  response_deadline: string | null;
  trips: CaseTripDetail[];
  messages: OutboxMessage[];
}

export interface CaseStatusResponse {
  id: string;
  status: CaseStatus;
}

export interface TripDecisionInput {
  trip_id: string;
  trip_option_id: string;
}

export interface ApproveCasePayload {
  decisions: TripDecisionInput[];
  response_deadline: string;
  message_template?: string;
}

export interface RejectCasePayload {
  note: string;
}

export type DataSource = "api" | "mock";

export interface DataResult<T> {
  data: T;
  source: DataSource;
}

export const DEFAULT_MESSAGE_TEMPLATE =
  "Halo {nama}, terkait peringatan cuaca di perairan tujuan, Trip Anda telah kami jadwalkan ulang sesuai Keputusan Trip. Silakan pilih opsi Anda (ikut, voucher, atau refund) melalui Tautan Opsi sebelum tenggat waktu.";

// --- Fallback data mock sesuai kontrak docs/openapi.yml (issue #5) sampai #24 terpasang ---

interface MockCaseRecord {
  summary: CaseSummary;
  detail: CaseDetail;
  rejectionCount: number;
  rejectionNote: string | null;
}

const mockStore: MockCaseRecord[] = [
  {
    summary: {
      id: "c42a1b80-7e44-4d1a-9b10-000000000042",
      status: "submitted",
      trigger_kind: "storm_simulation",
      trip_count: 2,
      created_at: "2026-12-21T01:05:00+07:00",
    },
    rejectionCount: 0,
    rejectionNote: null,
    detail: {
      id: "c42a1b80-7e44-4d1a-9b10-000000000042",
      status: "submitted",
      response_deadline: "2026-12-22T18:00:00+07:00",
      trips: [
        {
          trip_id: "11111111-1111-4111-8111-000000000001",
          departure_at: "2026-12-23T07:00:00+07:00",
          decision: null,
          options: [
            {
              id: "aaaa1111-1111-4111-8111-000000000001",
              kind: "swap_vessel",
              summary:
                "Ganti ke KM Weh Jaya (batas gelombang 3,0 m, kapasitas 20 Peserta) pada jadwal yang sama.",
              new_departure_at: null,
              new_vessel_id: "ves-weh-jaya-01",
              new_route_id: null,
              cash_simulation: {
                all_join: { held: 18000000, out: 0, vendor_lost: 0 },
                mixed: { held: 14400000, out: 3600000, vendor_lost: 0 },
                all_refund: { held: 0, out: 18000000, vendor_lost: 1500000 },
              },
            },
            {
              id: "aaaa1111-1111-4111-8111-000000000002",
              kind: "postpone",
              summary:
                "Tunda keberangkatan ke 25 Des 2026 pukul 07.00 WIB saat tinggi gelombang turun ke 1,25 m.",
              new_departure_at: "2026-12-25T07:00:00+07:00",
              new_vessel_id: null,
              new_route_id: null,
              cash_simulation: {
                all_join: { held: 18000000, out: 0, vendor_lost: 600000 },
                mixed: { held: 12600000, out: 5400000, vendor_lost: 600000 },
                all_refund: { held: 0, out: 18000000, vendor_lost: 1500000 },
              },
            },
            {
              id: "aaaa1111-1111-4111-8111-000000000003",
              kind: "cancel",
              summary:
                "Batalkan Trip dan tawarkan voucher 110% atau refund penuh sesuai Kebijakan Pembatalan.",
              new_departure_at: null,
              new_vessel_id: null,
              new_route_id: null,
              cash_simulation: {
                all_join: { held: 0, out: 18000000, vendor_lost: 1500000 },
                mixed: { held: 7200000, out: 10800000, vendor_lost: 1500000 },
                all_refund: { held: 0, out: 18000000, vendor_lost: 1500000 },
              },
            },
          ],
        },
        {
          trip_id: "11111111-1111-4111-8111-000000000002",
          departure_at: "2026-12-23T08:30:00+07:00",
          decision: null,
          options: [
            {
              id: "bbbb2222-2222-4222-8222-000000000001",
              kind: "reroute",
              summary:
                "Alihkan ke Rute Rubiah–Iboih (tidak terdampak menurut data, biaya tambahan Rp150.000).",
              new_departure_at: null,
              new_vessel_id: null,
              new_route_id: "route-rubiah-iboih",
              cash_simulation: {
                all_join: { held: 14000000, out: 150000, vendor_lost: 0 },
                mixed: { held: 10500000, out: 3650000, vendor_lost: 0 },
                all_refund: { held: 0, out: 14000000, vendor_lost: 900000 },
              },
            },
            {
              id: "bbbb2222-2222-4222-8222-000000000002",
              kind: "postpone",
              summary:
                "Tunda keberangkatan ke 25 Des 2026 pukul 08.30 WIB menunggu jendela cuaca tenang.",
              new_departure_at: "2026-12-25T08:30:00+07:00",
              new_vessel_id: null,
              new_route_id: null,
              cash_simulation: {
                all_join: { held: 14000000, out: 0, vendor_lost: 450000 },
                mixed: { held: 9800000, out: 4200000, vendor_lost: 450000 },
                all_refund: { held: 0, out: 14000000, vendor_lost: 900000 },
              },
            },
          ],
        },
      ],
      messages: [
        {
          id: "msg-001",
          participant_name: "Nadia Putri",
          kind: "initial",
          body: "Halo Nadia, terkait peringatan cuaca di perairan Sabang, Trip Anda kami ajukan penyesuaian jadwal. Silakan pilih opsi Anda sebelum 22 Des 18.00 WIB.",
          wa_url: "https://wa.me/6281234567890",
          sent_at: null,
        },
      ],
    },
  },
  {
    summary: {
      id: "c41a1b80-7e44-4d1a-9b10-000000000041",
      status: "draft",
      trigger_kind: "sailing_notice",
      trip_count: 1,
      created_at: "2026-12-20T14:20:00+07:00",
    },
    rejectionCount: 0,
    rejectionNote: null,
    detail: {
      id: "c41a1b80-7e44-4d1a-9b10-000000000041",
      status: "draft",
      response_deadline: null,
      trips: [
        {
          trip_id: "22222222-2222-4222-8222-000000000001",
          departure_at: "2026-12-24T06:30:00+07:00",
          decision: null,
          options: [
            {
              id: "cccc3333-3333-4333-8333-000000000001",
              kind: "postpone",
              summary:
                "Tunda ke 26 Des 2026 pukul 06.30 WIB setelah masa berlaku Maklumat Pelayaran berakhir.",
              new_departure_at: "2026-12-26T06:30:00+07:00",
              new_vessel_id: null,
              new_route_id: null,
              cash_simulation: {
                all_join: { held: 9600000, out: 0, vendor_lost: 300000 },
                mixed: { held: 6720000, out: 2880000, vendor_lost: 300000 },
                all_refund: { held: 0, out: 9600000, vendor_lost: 800000 },
              },
            },
            {
              id: "cccc3333-3333-4333-8333-000000000002",
              kind: "cancel",
              summary:
                "Batalkan Trip karena penutupan dermaga Balohan dan terbitkan voucher atau refund.",
              new_departure_at: null,
              new_vessel_id: null,
              new_route_id: null,
              cash_simulation: {
                all_join: { held: 0, out: 9600000, vendor_lost: 800000 },
                mixed: { held: 3840000, out: 5760000, vendor_lost: 800000 },
                all_refund: { held: 0, out: 9600000, vendor_lost: 800000 },
              },
            },
          ],
        },
      ],
      messages: [],
    },
  },
  {
    summary: {
      id: "c40a1b80-7e44-4d1a-9b10-000000000040",
      status: "awaiting_responses",
      trigger_kind: "bmkg_warning",
      trip_count: 1,
      created_at: "2026-12-19T09:10:00+07:00",
    },
    rejectionCount: 0,
    rejectionNote: null,
    detail: {
      id: "c40a1b80-7e44-4d1a-9b10-000000000040",
      status: "awaiting_responses",
      response_deadline: "2026-12-21T20:00:00+07:00",
      trips: [
        {
          trip_id: "33333333-3333-4333-8333-000000000001",
          departure_at: "2026-12-22T07:30:00+07:00",
          decision: "dddd4444-4444-4444-8444-000000000001",
          options: [
            {
              id: "dddd4444-4444-4444-8444-000000000001",
              kind: "reroute",
              summary:
                "Alihkan ke Rute Teluk Sabang (perairan terlindung, tidak terdampak menurut data).",
              new_departure_at: null,
              new_vessel_id: null,
              new_route_id: "route-teluk-sabang",
              cash_simulation: {
                all_join: { held: 12000000, out: 0, vendor_lost: 0 },
                mixed: { held: 9600000, out: 2400000, vendor_lost: 0 },
                all_refund: { held: 0, out: 12000000, vendor_lost: 500000 },
              },
            },
          ],
        },
      ],
      messages: [
        {
          id: "msg-010",
          participant_name: "Raka Pratama",
          kind: "initial",
          body: "Halo Raka, Trip Anda dialihkan ke Rute Teluk Sabang karena peringatan gelombang BMKG. Silakan konfirmasi pilihan Anda.",
          wa_url: "https://wa.me/6281311112222",
          sent_at: "2026-12-19T10:00:00+07:00",
        },
      ],
    },
  },
];

function shouldFallbackToMock(error: unknown): boolean {
  if (!(error instanceof ApiError)) return false;
  return (
    error.status === 404 ||
    error.status === 405 ||
    error.status === 401 ||
    error.status >= 500 ||
    error.code === "network_error"
  );
}

function clone<T>(value: T): T {
  return structuredClone(value);
}

function findMockRecord(id: string): MockCaseRecord | undefined {
  return mockStore.find((item) => item.summary.id === id);
}

export async function listCases(
  signal?: AbortSignal,
): Promise<DataResult<CaseSummary[]>> {
  try {
    const data = await apiRequest<CaseSummary[]>("/api/cases", {
      method: "GET",
      signal,
    });
    return { data, source: "api" };
  } catch (error) {
    if (shouldFallbackToMock(error)) {
      return {
        data: mockStore.map((item) => clone(item.summary)),
        source: "mock",
      };
    }
    throw error;
  }
}

export async function getCaseDetail(
  id: string,
  signal?: AbortSignal,
): Promise<DataResult<CaseDetail>> {
  try {
    const data = await apiRequest<CaseDetail>(`/api/cases/${encodeURIComponent(id)}`, {
      method: "GET",
      signal,
    });
    return { data, source: "api" };
  } catch (error) {
    if (shouldFallbackToMock(error)) {
      const record = findMockRecord(id);
      if (!record) {
        throw new ApiError(404, "not_found", "Kasus tidak ditemukan.");
      }
      return { data: clone(record.detail), source: "mock" };
    }
    throw error;
  }
}

export async function submitCase(
  id: string,
): Promise<DataResult<CaseStatusResponse>> {
  try {
    const data = await apiRequest<CaseStatusResponse>(
      `/api/cases/${encodeURIComponent(id)}/submit`,
      { method: "POST" },
    );
    return { data, source: "api" };
  } catch (error) {
    if (shouldFallbackToMock(error)) {
      const record = findMockRecord(id);
      if (!record) {
        throw new ApiError(404, "not_found", "Kasus tidak ditemukan.");
      }
      if (record.detail.status !== "draft") {
        throw new ApiError(
          409,
          "case_not_submittable",
          "Hanya Kasus berstatus draf yang bisa diajukan ke Owner.",
        );
      }
      record.summary.status = "submitted";
      record.detail.status = "submitted";
      return {
        data: { id: record.detail.id, status: "submitted" },
        source: "mock",
      };
    }
    throw error;
  }
}

export async function approveCase(
  id: string,
  payload: ApproveCasePayload,
): Promise<DataResult<CaseStatusResponse>> {
  // Sesuai kontrak OpenAPI (additionalProperties: false): body hanya berisi
  // decisions, response_deadline, dan message_template — tidak pernah mengirim nominal.
  const strictBody: ApproveCasePayload = {
    decisions: payload.decisions.map((item) => ({
      trip_id: item.trip_id,
      trip_option_id: item.trip_option_id,
    })),
    response_deadline: payload.response_deadline,
    ...(payload.message_template?.trim()
      ? { message_template: payload.message_template.trim() }
      : {}),
  };

  try {
    const data = await apiRequest<CaseStatusResponse>(
      `/api/cases/${encodeURIComponent(id)}/approve`,
      {
        method: "POST",
        body: strictBody,
      },
    );
    return { data, source: "api" };
  } catch (error) {
    if (shouldFallbackToMock(error)) {
      const record = findMockRecord(id);
      if (!record) {
        throw new ApiError(404, "not_found", "Kasus tidak ditemukan.");
      }
      if (
        record.detail.status !== "draft" &&
        record.detail.status !== "submitted"
      ) {
        throw new ApiError(
          409,
          "case_not_approvable",
          "Kasus pada status ini tidak dapat disetujui.",
        );
      }
      const decisionMap = new Map(
        strictBody.decisions.map((item) => [item.trip_id, item.trip_option_id]),
      );
      record.detail.trips = record.detail.trips.map((trip) => ({
        ...trip,
        decision: decisionMap.get(trip.trip_id) ?? trip.decision,
      }));
      record.detail.response_deadline = strictBody.response_deadline;
      record.summary.status = "awaiting_responses";
      record.detail.status = "awaiting_responses";
      if (strictBody.message_template) {
        record.detail.messages = [
          {
            id: `msg-${Date.now()}`,
            participant_name: "Peserta Trip (draf Outbox)",
            kind: "initial",
            body: strictBody.message_template,
            wa_url: "https://wa.me/6281234567890",
            sent_at: null,
          },
          ...record.detail.messages,
        ];
      }
      return {
        data: { id: record.detail.id, status: "awaiting_responses" },
        source: "mock",
      };
    }
    throw error;
  }
}

export async function rejectCase(
  id: string,
  payload: RejectCasePayload,
): Promise<DataResult<CaseStatusResponse>> {
  const note = payload.note.trim();
  try {
    const data = await apiRequest<CaseStatusResponse>(
      `/api/cases/${encodeURIComponent(id)}/reject`,
      {
        method: "POST",
        body: { note },
      },
    );
    return { data, source: "api" };
  } catch (error) {
    if (shouldFallbackToMock(error)) {
      const record = findMockRecord(id);
      if (!record) {
        throw new ApiError(404, "not_found", "Kasus tidak ditemukan.");
      }
      record.rejectionCount += 1;
      record.rejectionNote = note;
      const nextStatus: CaseStatus =
        record.rejectionCount >= 2 ? "needs_manual_handling" : "rejected";
      record.summary.status = nextStatus;
      record.detail.status = nextStatus;
      return {
        data: { id: record.detail.id, status: nextStatus },
        source: "mock",
      };
    }
    throw error;
  }
}

// --- Helper tampilan UI ---

export function formatRupiah(amount: number): string {
  return new Intl.NumberFormat("id-ID", {
    style: "currency",
    currency: "IDR",
    maximumFractionDigits: 0,
  }).format(amount);
}

export function formatDateTimeId(iso: string | null): string {
  if (!iso) return "Belum ditentukan";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return new Intl.DateTimeFormat("id-ID", {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    timeZoneName: "short",
  }).format(date);
}

export function caseStatusMeta(status: CaseStatus): {
  label: string;
  badgeClass: string;
  dotClass: string;
} {
  switch (status) {
    case "draft":
      return {
        label: "Draf agen",
        badgeClass: "border-[#E2E8F0] bg-[#F8FAFC] text-[#334155]",
        dotClass: "bg-[#64748B]",
      };
    case "submitted":
      return {
        label: "Menunggu persetujuan",
        badgeClass: "border-[#FDE68A] bg-[#FFFBEB] text-[#92400E]",
        dotClass: "bg-[#D97706]",
      };
    case "approved":
    case "awaiting_responses":
      return {
        label: "Menunggu jawaban Peserta",
        badgeClass: "border-[#BAE6FD] bg-[#F0F9FF] text-[#0369A1]",
        dotClass: "bg-[#0284C7]",
      };
    case "done":
      return {
        label: "Selesai",
        badgeClass: "border-[#A7F3D0] bg-[#ECFDF5] text-[#047857]",
        dotClass: "bg-[#059669]",
      };
    case "rejected":
      return {
        label: "Ditolak Owner",
        badgeClass: "border-[#FECACA] bg-[#FEF2F2] text-[#B91C1C]",
        dotClass: "bg-[#DC2626]",
      };
    case "needs_manual_handling":
      return {
        label: "Perlu Penanganan Manual",
        badgeClass: "border-[#FCA5A5] bg-[#FEF2F2] text-[#991B1B]",
        dotClass: "bg-[#DC2626]",
      };
  }
}

export function triggerKindLabel(kind: TriggerKind): string {
  switch (kind) {
    case "bmkg_warning":
      return "Peringatan Gelombang BMKG";
    case "sailing_notice":
      return "Maklumat Pelayaran";
    case "storm_simulation":
      return "Simulasi Badai";
  }
}

export function optionKindLabel(kind: TripOptionKind): string {
  switch (kind) {
    case "postpone":
      return "Tunda Trip";
    case "swap_vessel":
      return "Ganti Kapal";
    case "reroute":
      return "Alih Rute";
    case "cancel":
      return "Batalkan Trip";
  }
}
