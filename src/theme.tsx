import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { safeGetItem, safeSetItem } from "./storage";

export type Theme = "light" | "dark";

const THEME_KEY = "rizkimotor.theme";
const THEME_EVENT = "rizkimotor:theme-change";

function readStoredTheme(): Theme {
  const saved = safeGetItem(THEME_KEY);
  return saved === "light" || saved === "dark" ? saved : "dark";
}

/// Sinkronkan state antar-hook (mis. ThemeToggle di sidebar dan header)
/// via event internal — tanpa provider tambahan.
function broadcastTheme(theme: Theme) {
  window.dispatchEvent(new CustomEvent<Theme>(THEME_EVENT, { detail: theme }));
}

export function useTheme() {
  const [theme, setTheme] = useState<Theme>(readStoredTheme);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    safeSetItem(THEME_KEY, theme);
  }, [theme]);

  useEffect(() => {
    const onExternalChange = (event: Event) => {
      const next = (event as CustomEvent<Theme>).detail;
      if (next) setTheme(next);
    };
    window.addEventListener(THEME_EVENT, onExternalChange);
    return () => window.removeEventListener(THEME_EVENT, onExternalChange);
  }, []);

  const toggle = useCallback(() => {
    setTheme((current: Theme) => {
      const next = current === "dark" ? "light" : "dark";
      broadcastTheme(next);
      return next;
    });
  }, []);

  return useMemo(() => ({ theme, toggle }), [theme, toggle]);
}

const ThemeContext = createContext<Theme>("dark");

/// Provider opsional agar komponen presentasi (mis. Receipt) bisa membaca
/// tema aktif tanpa memanggil useTheme() sendiri.
export function ThemeModeProvider({ children }: { children: ReactNode }) {
  const { theme } = useTheme();
  return <ThemeContext.Provider value={theme}>{children}</ThemeContext.Provider>;
}

export const useThemeMode = () => useContext(ThemeContext);
