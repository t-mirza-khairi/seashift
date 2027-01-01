const DEFAULT_TIMEOUT_MS = 15_000;

let unauthorizedHandler: (() => void) | null = null;

export function setUnauthorizedHandler(handler: (() => void) | null): void {
  unauthorizedHandler = handler;
}

function isPublicAuthOrOptionPath(path: string): boolean {
  return (
    path === "/api/auth/login" ||
    path === "/api/auth/register" ||
    path === "/api/auth/join" ||
    path.startsWith("/api/opsi/")
  );
}

interface BackendErrorEnvelope {
  error?: {
    code?: unknown;
    message?: unknown;
  };
}

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
  }
}

export interface ApiRequestOptions {
  method?: "GET" | "POST" | "PUT" | "PATCH" | "DELETE";
  body?: unknown;
  timeoutMs?: number;
  signal?: AbortSignal;
}

function assertSafeApiPath(path: string): void {
  if (!path.startsWith("/api/") || path.startsWith("//") || path.includes("://")) {
    throw new Error(`Path API tidak valid: ${path}`);
  }
}

function defaultMessageForStatus(status: number): string {
  if (status === 401) return "Sesi Anda berakhir. Silakan masuk kembali.";
  if (status === 403) return "Anda tidak memiliki izin untuk tindakan ini.";
  if (status === 422) return "Data yang dikirim tidak valid.";
  if (status === 429) return "Terlalu banyak percobaan. Silakan tunggu sebentar lalu coba lagi.";
  if (status >= 500) return "Terjadi kesalahan di server. Coba lagi nanti.";
  return "Permintaan gagal diproses.";
}

async function parseJsonSafe(response: Response): Promise<unknown> {
  const contentType = response.headers.get("content-type") ?? "";
  if (!contentType.toLowerCase().includes("application/json")) {
    return null;
  }
  try {
    return await response.json();
  } catch {
    return null;
  }
}

export async function apiRequest<T>(
  path: string,
  options: ApiRequestOptions = {},
): Promise<T> {
  assertSafeApiPath(path);

  const {
    method = "GET",
    body,
    timeoutMs = DEFAULT_TIMEOUT_MS,
    signal: externalSignal,
  } = options;

  const controller = new AbortController();
  let timedOut = false;

  const timeoutId = window.setTimeout(() => {
    timedOut = true;
    controller.abort();
  }, timeoutMs);

  const handleExternalAbort = () => controller.abort();
  if (externalSignal) {
    if (externalSignal.aborted) {
      window.clearTimeout(timeoutId);
      throw new ApiError(0, "aborted", "Permintaan dibatalkan.");
    }
    externalSignal.addEventListener("abort", handleExternalAbort, { once: true });
  }

  const headers: Record<string, string> = {
    Accept: "application/json",
  };

  let serializedBody: BodyInit | undefined;
  if (body instanceof FormData) {
    serializedBody = body;
  } else if (body !== undefined) {
    headers["Content-Type"] = "application/json";
    serializedBody = JSON.stringify(body);
  }

  let response: Response;
  try {
    response = await fetch(path, {
      method,
      headers,
      body: serializedBody,
      credentials: "include",
      cache: "no-store",
      signal: controller.signal,
    });
  } catch {
    if (timedOut) {
      throw new ApiError(408, "timeout", "Waktu koneksi habis. Silakan coba lagi.");
    }
    if (externalSignal?.aborted) {
      throw new ApiError(0, "aborted", "Permintaan dibatalkan.");
    }
    throw new ApiError(0, "network_error", "Tidak dapat terhubung ke server.");
  } finally {
    window.clearTimeout(timeoutId);
    externalSignal?.removeEventListener("abort", handleExternalAbort);
  }

  if (response.status === 204) {
    return undefined as T;
  }

  const payload = await parseJsonSafe(response);

  if (!response.ok) {
    const envelope = payload as BackendErrorEnvelope | null;
    const code =
      typeof envelope?.error?.code === "string"
        ? envelope.error.code
        : "request_failed";
    const message =
      typeof envelope?.error?.message === "string" && envelope.error.message.trim()
        ? envelope.error.message
        : defaultMessageForStatus(response.status);

    if (
      response.status === 401 &&
      code !== "wrong_password" &&
      !isPublicAuthOrOptionPath(path)
    ) {
      unauthorizedHandler?.();
    }

    throw new ApiError(response.status, code, message);
  }

  return payload as T;
}
