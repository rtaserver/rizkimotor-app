import { useEffect, useState } from "react";

/// Tunda nilai berubah (mis. kata kunci pencarian) selama `delay` ms.
/// Menggantikan pola setTimeout yang sebelumnya disalin di halaman
/// Pelanggan, Utang, Laporan, dan Transaksi.
export function useDebounce<T>(value: T, delay = 200): T {
  const [debounced, setDebounced] = useState(value);
  useEffect(() => {
    const timer = window.setTimeout(() => setDebounced(value), delay);
    return () => window.clearTimeout(timer);
  }, [value, delay]);
  return debounced;
}

/// Panggil `onEscape` saat tombol Escape ditekan, hanya ketika `active`.
/// Menggantikan listener keydown yang disalin di Dashboard, KasirPage, dan ui.Modal.
export function useEscapeClose(active: boolean, onEscape: () => void) {
  useEffect(() => {
    if (!active) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onEscape();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active, onEscape]);
}
