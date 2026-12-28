type ClipboardLike = Pick<Clipboard, "writeText">;

/**
 * Menyalin teks ke clipboard. Mengembalikan false bila browser tidak mendukung
 * atau menolak izin, supaya halaman bisa meminta pengguna menyalin manual.
 */
export async function copyText(
  text: string,
  clipboard: ClipboardLike | undefined = globalThis.navigator?.clipboard,
): Promise<boolean> {
  if (!clipboard) return false;
  try {
    await clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}
