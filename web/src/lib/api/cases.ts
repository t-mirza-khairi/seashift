import { ApiError, apiRequest } from "./client";
import type { VesselType } from "./master";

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
  trip_names?: string[];
  next_departure_at?: string | null;
  last_trigger_at?: string;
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

export interface TripDestination {
  id: string;
  name: string;
}

export type AffectedReason =
  | {
      kind: "wave";
      sea_area_name: string;
      wave_max_m: number;
      vessel_max_wave_m: number;
    }
  | {
      kind: "notice_destination";
      destination_id: string;
    }
  | {
      kind: "notice_vessel_type";
      vessel_type: VesselType;
    };

export interface TripOption {
  id: string;
  kind: TripOptionKind;
  summary: string;
  new_departure_at: string | null;
  new_vessel_id: string | null;
  new_vessel_name?: string | null;
  new_route_id: string | null;
  new_route_name?: string | null;
  cash_simulation: CashSimulation;
}

export interface CaseTripDetail {
  trip_id: string;
  departure_at: string;
  route_name?: string;
  vessel_name?: string;
  destinations?: TripDestination[];
  participant_count?: number;
  reasons?: AffectedReason[];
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

/** Respons POST /api/cases/{id}/{submit|approve|reject} sesuai docs/openapi.yml dan api/src/approval.rs. */
export interface CaseStatusResponse {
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
  "Halo {nama}, terkait kondisi cuaca atau pelayaran, ada perubahan pada Trip Anda. Silakan lihat Keputusan Trip dan sampaikan pilihan Anda melalui Tautan Opsi.";

// --- Fallback data mock untuk GET /api/cases dan GET /api/cases/{id} selama endpoint baca belum terpasang ---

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
      trip_names: ["Snorkeling Rubiah & Iboih", "Diving Pulau Rondo"],
      next_departure_at: "2026-12-29T07:00:00+07:00",
      last_trigger_at: "2026-12-21T01:05:00+07:00",
      created_at: "2026-12-21T01:05:00+07:00",
    },
    rejectionCount: 0,
    rejectionNote: null,
    detail: {
      id: "c42a1b80-7e44-4d1a-9b10-000000000042",
      status: "submitted",
      response_deadline: "2026-12-28T18:00:00+07:00",
      trips: [
        {
          trip_id: "11111111-1111-4111-8111-000000000001",
          departure_at: "2026-12-29T07:00:00+07:00",
          route_name: "Snorkeling Rubiah & Iboih",
          vessel_name: "KM Sabang 01",
          destinations: [
            { id: "dest-rubiah", name: "Pulau Rubiah" },
            { id: "dest-iboih", name: "Pantai Iboih" },
          ],
          participant_count: 12,
          reasons: [
            {
              kind: "wave",
              sea_area_name: "Perairan Sabang Banda Aceh",
              wave_max_m: 2.5,
              vessel_max_wave_m: 1.5,
            },
          ],
          decision: null,
          options: [
            {
              id: "aaaa1111-1111-4111-8111-000000000001",
              kind: "swap_vessel",
              summary:
                "KM Weh Jaya memiliki batas gelombang 3,0 m dan kapasitas 20 Peserta sehingga jadwal dan Rute tetap berjalan.",
              new_departure_at: null,
              new_vessel_id: "ves-weh-jaya-01",
              new_vessel_name: "KM Weh Jaya",
              new_route_id: null,
              new_route_name: null,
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
                "Prakiraan tinggi gelombang turun ke 1,25 m pada 30 Des sehingga masih di bawah batas KM Sabang 01.",
              new_departure_at: "2026-12-30T07:00:00+07:00",
              new_vessel_id: null,
              new_vessel_name: null,
              new_route_id: null,
              new_route_name: null,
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
                "Opsi terakhir bila tidak ingin memindahkan Kapal maupun menunda jadwal; Peserta memilih voucher atau refund.",
              new_departure_at: null,
              new_vessel_id: null,
              new_vessel_name: null,
              new_route_id: null,
              new_route_name: null,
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
          departure_at: "2026-12-29T08:30:00+07:00",
          route_name: "Diving Pulau Rondo",
          vessel_name: "KM Rondo Explorer",
          destinations: [{ id: "dest-rondo", name: "Pulau Rondo" }],
          participant_count: 8,
          reasons: [
            {
              kind: "notice_destination",
              destination_id: "dest-rondo",
            },
          ],
          decision: null,
          options: [
            {
              id: "bbbb2222-2222-4222-8222-000000000001",
              kind: "reroute",
              summary:
                "Rute Rubiah–Iboih tidak terdampak menurut data Maklumat dengan biaya tambahan Rute Rp150.000.",
              new_departure_at: null,
              new_vessel_id: null,
              new_vessel_name: null,
              new_route_id: "route-rubiah-iboih",
              new_route_name: "Rute Rubiah–Iboih",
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
                "Menunggu jendela cuaca tenang dan berakhirnya pembatasan di Pulau Rondo.",
              new_departure_at: "2026-12-30T08:30:00+07:00",
              new_vessel_id: null,
              new_vessel_name: null,
              new_route_id: null,
              new_route_name: null,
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
          body: "Halo Nadia, terkait peringatan cuaca di perairan Sabang, Trip Anda kami ajukan penyesuaian jadwal. Silakan pilih opsi Anda sebelum 28 Des 18.00 WIB.",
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
      trip_names: ["Jelajah Balohan–Rubiah"],
      next_departure_at: "2026-12-29T06:30:00+07:00",
      last_trigger_at: "2026-12-20T14:20:00+07:00",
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
          departure_at: "2026-12-29T06:30:00+07:00",
          route_name: "Jelajah Balohan–Rubiah",
          vessel_name: "KM Balohan Open",
          destinations: [
            { id: "dest-balohan", name: "Dermaga Balohan" },
            { id: "dest-rubiah", name: "Pulau Rubiah" },
          ],
          participant_count: 6,
          reasons: [
            {
              kind: "notice_vessel_type",
              vessel_type: "open_deck",
            },
          ],
          decision: null,
          options: [
            {
              id: "cccc3333-3333-4333-8333-000000000001",
              kind: "postpone",
              summary:
                "Masa berlaku Maklumat Pelayaran berakhir sebelum 31 Des pagi.",
              new_departure_at: "2026-12-31T06:30:00+07:00",
              new_vessel_id: null,
              new_vessel_name: null,
              new_route_id: null,
              new_route_name: null,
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
              new_vessel_name: null,
              new_route_id: null,
              new_route_name: null,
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
      trip_names: ["Sabang Utara"],
      next_departure_at: "2026-12-29T07:30:00+07:00",
      last_trigger_at: "2026-12-19T09:10:00+07:00",
      created_at: "2026-12-19T09:10:00+07:00",
    },
    rejectionCount: 0,
    rejectionNote: null,
    detail: {
      id: "c40a1b80-7e44-4d1a-9b10-000000000040",
      status: "awaiting_responses",
      response_deadline: "2026-12-28T20:00:00+07:00",
      trips: [
        {
          trip_id: "33333333-3333-4333-8333-000000000001",
          departure_at: "2026-12-29T07:30:00+07:00",
          route_name: "Sabang Utara",
          vessel_name: "KM Sabang 02",
          destinations: [{ id: "dest-utara", name: "Tanjung Sabang" }],
          participant_count: 10,
          reasons: [
            {
              kind: "wave",
              sea_area_name: "Perairan Sabang Banda Aceh",
              wave_max_m: 2.0,
              vessel_max_wave_m: 1.5,
            },
          ],
          decision: "dddd4444-4444-4444-8444-000000000001",
          options: [
            {
              id: "dddd4444-4444-4444-8444-000000000001",
              kind: "reroute",
              summary:
                "Perairan Teluk Sabang tidak terdampak menurut data peringatan gelombang.",
              new_departure_at: null,
              new_vessel_id: null,
              new_vessel_name: null,
              new_route_id: "route-teluk-sabang",
              new_route_name: "Rute Teluk Sabang",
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

/**
 * Fallback mock hanya dipakai untuk endpoint baca GET /api/cases dan GET /api/cases/{id}
 * apabila route tersebut belum terpasang di server (404/405/501 tanpa envelope error JSON
 * dari handler backend). Error autentikasi (401), izin (403), dan error bisnis tidak pernah
 * ditelan menjadi mock.
 */
function isReadEndpointMissing(error: unknown): boolean {
  if (!(error instanceof ApiError)) return false;
  if (error.status === 405 || error.status === 501) return true;
  return error.status === 404 && error.code === "request_failed";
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
    if (isReadEndpointMissing(error)) {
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
    const data = await apiRequest<CaseDetail>(
      `/api/cases/${encodeURIComponent(id)}`,
      {
        method: "GET",
        signal,
      },
    );
    return { data, source: "api" };
  } catch (error) {
    if (isReadEndpointMissing(error)) {
      const record = findMockRecord(id);
      if (!record) {
        throw new ApiError(404, "not_found", "Kasus tidak ditemukan.");
      }
      return { data: clone(record.detail), source: "mock" };
    }
    throw error;
  }
}

/**
 * POST /api/cases/{id}/submit — selalu memanggil API asli (issue #24).
 * Tidak ada fallback mock diam-diam; error backend diteruskan apa adanya.
 */
export async function submitCase(
  id: string,
): Promise<DataResult<CaseStatusResponse>> {
  const data = await apiRequest<CaseStatusResponse>(
    `/api/cases/${encodeURIComponent(id)}/submit`,
    { method: "POST" },
  );
  return { data, source: "api" };
}

/**
 * POST /api/cases/{id}/approve — selalu memanggil API asli (issue #24).
 * Body dibentuk ketat sesuai #[serde(deny_unknown_fields)] di api/src/approval.rs
 * dan tidak pernah mengirim nominal.
 */
export async function approveCase(
  id: string,
  payload: ApproveCasePayload,
): Promise<DataResult<CaseStatusResponse>> {
  const trimmedTemplate = payload.message_template?.trim();
  const strictBody: ApproveCasePayload = {
    decisions: payload.decisions.map((item) => ({
      trip_id: item.trip_id,
      trip_option_id: item.trip_option_id,
    })),
    response_deadline: payload.response_deadline,
    ...(trimmedTemplate ? { message_template: trimmedTemplate } : {}),
  };

  const data = await apiRequest<CaseStatusResponse>(
    `/api/cases/${encodeURIComponent(id)}/approve`,
    {
      method: "POST",
      body: strictBody,
    },
  );
  return { data, source: "api" };
}

/**
 * POST /api/cases/{id}/reject — selalu memanggil API asli (issue #24).
 * Body hanya berisi { note } sesuai RejectInput di api/src/approval.rs.
 */
export async function rejectCase(
  id: string,
  payload: RejectCasePayload,
): Promise<DataResult<CaseStatusResponse>> {
  const data = await apiRequest<CaseStatusResponse>(
    `/api/cases/${encodeURIComponent(id)}/reject`,
    {
      method: "POST",
      body: { note: payload.note.trim() },
    },
  );
  return { data, source: "api" };
}

// --- Simulasi aksi lokal (dipakai eksplisit hanya bila sumber data layar adalah mock) ---

export function simulateMockSubmit(id: string): DataResult<CaseStatusResponse> {
  const record = findMockRecord(id);
  if (!record) {
    throw new ApiError(404, "not_found", "Kasus tidak ditemukan.");
  }
  if (record.detail.status !== "draft") {
    throw new ApiError(
      409,
      "wrong_case_status",
      "status Kasus tidak mengizinkan tindakan ini",
    );
  }
  record.summary.status = "submitted";
  record.detail.status = "submitted";
  return { data: { status: "submitted" }, source: "mock" };
}

export function simulateMockApprove(
  id: string,
  payload: ApproveCasePayload,
): DataResult<CaseStatusResponse> {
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
      "wrong_case_status",
      "status Kasus tidak mengizinkan tindakan ini",
    );
  }
  const decisionMap = new Map(
    payload.decisions.map((item) => [item.trip_id, item.trip_option_id]),
  );
  record.detail.trips = record.detail.trips.map((trip) => ({
    ...trip,
    decision: decisionMap.get(trip.trip_id) ?? trip.decision,
  }));
  record.detail.response_deadline = payload.response_deadline;
  record.summary.status = "awaiting_responses";
  record.detail.status = "awaiting_responses";
  const template = payload.message_template?.trim();
  if (template) {
    record.detail.messages = [
      {
        id: `msg-${Date.now()}`,
        participant_name: "Peserta Trip (draf Outbox)",
        kind: "initial",
        body: template,
        wa_url: "https://wa.me/6281234567890",
        sent_at: null,
      },
      ...record.detail.messages,
    ];
  }
  return { data: { status: "awaiting_responses" }, source: "mock" };
}

export function simulateMockReject(
  id: string,
  payload: RejectCasePayload,
): DataResult<CaseStatusResponse> {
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
      "wrong_case_status",
      "status Kasus tidak mengizinkan tindakan ini",
    );
  }
  record.rejectionCount += 1;
  record.rejectionNote = payload.note.trim();
  const nextStatus: CaseStatus =
    record.rejectionCount >= 2 ? "needs_manual_handling" : "rejected";
  record.summary.status = nextStatus;
  record.detail.status = nextStatus;
  return { data: { status: nextStatus }, source: "mock" };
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
    timeZone: "Asia/Jakarta",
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
