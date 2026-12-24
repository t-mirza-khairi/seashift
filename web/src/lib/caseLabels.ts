const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/** ID Kasus dari backend selalu UUID; ID contoh (KAS-042, demo-…) tidak boleh dikirim ke API. */
export function isUuid(id: string): boolean {
  return UUID.test(id);
}
