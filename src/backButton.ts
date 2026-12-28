// Tombol kembali (gestur) Android: bila ada dialog, lembar keranjang, atau menu
// samping yang terbuka, tombol kembali menutup yang paling atas alih-alih
// langsung keluar dari aplikasi. Bila tidak ada yang terbuka, perilaku bawaan
// sistem tetap dipakai karena listener hanya terpasang selama ada penangan.
import { onBackButtonPress } from "@tauri-apps/api/app";
import { isTauri, type PluginListener } from "@tauri-apps/api/core";
import { isMobilePlatform } from "./platform";

type Entry = { id: number; onBack: () => void };

let nextId = 1;
const stack: Entry[] = [];
let listener: PluginListener | null = null;
let registering = false;

/** Jumlah penangan yang sedang terdaftar (dipakai pengujian). */
export const backStackDepth = () => stack.length;

const supported = () => isTauri() && isMobilePlatform();

async function syncListener(): Promise<void> {
  if (!supported()) return;
  if (stack.length > 0) {
    if (listener || registering) return;
    registering = true;
    try {
      listener = await onBackButtonPress(() => {
        const top = stack[stack.length - 1];
        top?.onBack();
      });
    } catch {
      // Webview yang tidak mendukung event tombol kembali: biarkan perilaku bawaan.
    } finally {
      registering = false;
    }
    // Semua penangan sudah ditutup saat pendaftaran berjalan: lepas lagi.
    if (stack.length === 0) void syncListener();
    return;
  }
  if (listener) {
    const current = listener;
    listener = null;
    try {
      await current.unregister();
    } catch {
      // Listener sudah tidak aktif; tidak ada yang perlu dibersihkan.
    }
  }
}

/** Daftarkan penangan tombol kembali paling atas. Mengembalikan fungsi pelepas. */
export function pushBackHandler(onBack: () => void): () => void {
  const id = nextId++;
  stack.push({ id, onBack });
  void syncListener();
  return () => {
    const index = stack.findIndex((entry) => entry.id === id);
    if (index >= 0) stack.splice(index, 1);
    void syncListener();
  };
}
