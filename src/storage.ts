/**
 * Akses penyimpanan web yang aman untuk Android WebView.
 *
 * Di Android, localStorage dapat melempar exception saat storage penuh atau
 * mode penyamaran, dan mengembalikan null bila WebView dibangun dengan
 * `setDomStorageEnabled(false)`. Helper ini menelan error tersebut agar
 * aplikasi tetap berjalan (fitur seperti tema hanya kembali ke default),
 * bukan crash di layar putih.
 */

export function safeGetItem(key: string): string | null {
  try {
    return globalThis.localStorage?.getItem(key) ?? null;
  } catch {
    return null;
  }
}

export function safeSetItem(key: string, value: string): boolean {
  try {
    globalThis.localStorage?.setItem(key, value);
    return true;
  } catch {
    // Storage penuh / tidak tersedia — abaikan, state tetap hidup di memori.
    return false;
  }
}

export function safeRemoveItem(key: string) {
  try {
    globalThis.localStorage?.removeItem(key);
  } catch {
    /* diabaikan */
  }
}
