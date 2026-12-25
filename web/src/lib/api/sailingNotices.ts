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
  const data = await apiRequest<DestinationOption[]>("/api/destinations", {
    method: "GET",
    signal,
  });
  return { data, source: "api" };
}

export async function uploadSailingNotice(
  file: File,
  _destinations: DestinationOption[] = [],
  signal?: AbortSignal,
): Promise<DataResult<SailingNoticeDraft>> {
  const fileError = validateNoticeFile(file);
  if (fileError) {
    throw new ApiError(422, "invalid_input", fileError);
  }

  const formData = new FormData();
  formData.append("file", file);

  const data = await apiRequest<SailingNoticeDraft>("/api/sailing-notices", {
    method: "POST",
    body: formData,
    timeoutMs: 60_000,
    signal,
  });
  return { data, source: "api" };
}

export async function confirmSailingNotice(
  id: string,
  correction: NoticeCorrection,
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

  const data = await apiRequest<ConfirmNoticeResponse>(
    `/api/sailing-notices/${encodeURIComponent(id)}/confirm`,
    {
      method: "POST",
      body: strictBody,
    },
  );
  return { data, source: "api" };
}
