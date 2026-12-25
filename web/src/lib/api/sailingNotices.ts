import { ApiError, apiRequest } from "./client";
import type { DataResult } from "./cases";

export const MAX_NOTICE_BYTES = 10 * 1024 * 1024;

export const ALLOWED_NOTICE_MIME_TYPES = [
  "image/jpeg",
  "image/png",
  "image/webp",
  "application/pdf",
] as const;

export const NOTICE_FILE_ACCEPT = ".jpg,.jpeg,.png,.webp,.pdf,image/jpeg,image/png,image/webp,application/pdf";

export type NoticeConfidence = "high" | "low";

export type VesselType = "open_deck" | "cabin" | "speedboat";

export interface VesselTypeOption {
  value: VesselType;
  label: string;
  description: string;
}

export const VESSEL_TYPE_OPTIONS: VesselTypeOption[] = [
  {
    value: "open_deck",
    label: "Open Deck",
    description: "Perahu terbuka, batas gelombang rendah",
  },
  {
    value: "cabin",
    label: "Kabin",
    description: "Kapal berdek tertutup untuk penumpang",
  },
  {
    value: "speedboat",
    label: "Speedboat",
    description: "Kapal cepat antar-pulau",
  },
];

export interface DestinationOption {
  id: string;
  name: string;
  sea_area_code: string;
}

export interface NoticeParsed {
  closed_destination_ids: string[];
  closed_vessel_types: VesselType[];
  valid_from: string;
  valid_until: string;
  confidence?: NoticeConfidence;
}

export interface NoticeCorrection {
  closed_destination_ids: string[];
  closed_vessel_types: VesselType[];
  valid_from: string;
  valid_until: string;
}

export interface SailingNoticeDraft {
  id: string;
  status: "read" | "confirmed";
  parsed: NoticeParsed;
}

export interface ConfirmNoticeResponse {
  case_id: string;
}

// --- Fallback data mock sesuai kontrak docs/openapi.yml sampai #28 terpasang di router ---

const MOCK_DESTINATIONS: DestinationOption[] = [
  {
    id: "d1000000-0000-4000-8000-000000000001",
    name: "Pulau Rubiah",
    sea_area_code: "ID-SABANG-01",
  },
  {
    id: "d1000000-0000-4000-8000-000000000002",
    name: "Pantai Iboih",
    sea_area_code: "ID-SABANG-01",
  },
  {
    id: "d1000000-0000-4000-8000-000000000003",
    name: "Pulau Rondo",
    sea_area_code: "ID-SABANG-01",
  },
  {
    id: "d1000000-0000-4000-8000-000000000004",
    name: "Pelabuhan Balohan",
    sea_area_code: "ID-SABANG-01",
  },
];

function shouldFallbackToMock(error: unknown): boolean {
  if (!(error instanceof ApiError)) return false;
  return (
    error.status === 404 ||
    error.status === 405 ||
    error.status === 501 ||
    error.status === 401 ||
    error.code === "network_error"
  );
}

function buildMockDraft(
  file: File,
  destinations: DestinationOption[],
): SailingNoticeDraft {
  const now = new Date();
  const validFrom = new Date(now.getTime() + 2 * 60 * 60 * 1000);
  const validUntil = new Date(now.getTime() + 38 * 60 * 60 * 1000);
  const fallbackDestinations =
    destinations.length > 0 ? destinations : MOCK_DESTINATIONS;
  const closedDest = fallbackDestinations.slice(0, 1).map((item) => item.id);
  const lowerName = file.name.toLowerCase();
  const confidence: NoticeConfidence =
    lowerName.includes("buram") || lowerName.includes("blur") ? "low" : "high";

  return {
    id: `mock-notice-${Date.now()}`,
    status: "read",
    parsed: {
      closed_destination_ids: closedDest,
      closed_vessel_types: ["open_deck"],
      valid_from: validFrom.toISOString(),
      valid_until: validUntil.toISOString(),
      confidence,
    },
  };
}

export function validateNoticeFile(file: File): string | null {
  const mime = file.type.toLowerCase();
  if (
    !ALLOWED_NOTICE_MIME_TYPES.includes(
      mime as (typeof ALLOWED_NOTICE_MIME_TYPES)[number],
    )
  ) {
    return "Format berkas harus JPG, PNG, WebP, atau PDF.";
  }
  if (file.size <= 0 || file.size > MAX_NOTICE_BYTES) {
    return "Ukuran berkas harus antara 1 byte sampai 10 MB.";
  }
  return null;
}

export function validateNoticeCorrection(
  correction: NoticeCorrection,
): string | null {
  const fromDate = new Date(correction.valid_from);
  const untilDate = new Date(correction.valid_until);

  if (Number.isNaN(fromDate.getTime()) || Number.isNaN(untilDate.getTime())) {
    return "Waktu mulai dan selesai berlaku wajib diisi dengan format valid.";
  }
  if (fromDate.getTime() >= untilDate.getTime()) {
    return "Waktu mulai berlaku harus lebih awal dari waktu berakhir.";
  }
  if (
    correction.closed_destination_ids.length === 0 &&
    correction.closed_vessel_types.length === 0
  ) {
    return "Pilih minimal satu Destinasi atau satu jenis Kapal yang ditutup.";
  }
  return null;
}

export function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export async function listDestinations(
  signal?: AbortSignal,
): Promise<DataResult<DestinationOption[]>> {
  try {
    const data = await apiRequest<DestinationOption[]>("/api/destinations", {
      method: "GET",
      signal,
    });
    return { data, source: "api" };
  } catch (error) {
    if (shouldFallbackToMock(error)) {
      return {
        data: structuredClone(MOCK_DESTINATIONS),
        source: "mock",
      };
    }
    throw error;
  }
}

export async function uploadSailingNotice(
  file: File,
  destinations: DestinationOption[] = [],
  signal?: AbortSignal,
): Promise<DataResult<SailingNoticeDraft>> {
  const fileError = validateNoticeFile(file);
  if (fileError) {
    throw new ApiError(422, "invalid_input", fileError);
  }

  const formData = new FormData();
  formData.append("file", file);

  try {
    const data = await apiRequest<SailingNoticeDraft>("/api/sailing-notices", {
      method: "POST",
      body: formData,
      timeoutMs: 60_000,
      signal,
    });
    return { data, source: "api" };
  } catch (error) {
    if (shouldFallbackToMock(error)) {
      return {
        data: buildMockDraft(file, destinations),
        source: "mock",
      };
    }
    throw error;
  }
}

export async function confirmSailingNotice(
  id: string,
  correction: NoticeCorrection,
  options: { preferMock?: boolean } = {},
): Promise<DataResult<ConfirmNoticeResponse>> {
  const validationError = validateNoticeCorrection(correction);
  if (validationError) {
    throw new ApiError(422, "invalid_input", validationError);
  }

  const strictBody: NoticeCorrection = {
    closed_destination_ids: Array.from(new Set(correction.closed_destination_ids)),
    closed_vessel_types: Array.from(new Set(correction.closed_vessel_types)),
    valid_from: correction.valid_from,
    valid_until: correction.valid_until,
  };

  if (options.preferMock) {
    return {
      data: { case_id: "c41a1b80-7e44-4d1a-9b10-000000000041" },
      source: "mock",
    };
  }

  try {
    const data = await apiRequest<ConfirmNoticeResponse>(
      `/api/sailing-notices/${encodeURIComponent(id)}/confirm`,
      {
        method: "POST",
        body: strictBody,
      },
    );
    return { data, source: "api" };
  } catch (error) {
    if (shouldFallbackToMock(error)) {
      return {
        data: { case_id: "c41a1b80-7e44-4d1a-9b10-000000000041" },
        source: "mock",
      };
    }
    throw error;
  }
}
