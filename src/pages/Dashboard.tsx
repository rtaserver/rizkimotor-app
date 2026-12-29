import { useEffect, useRef, useState } from "react";
import { modulesFor, ROLE_LABEL, type AuthUser, type ModuleKey } from "../auth";
import { ICONS, IconLogout, IconMenu, IconX } from "../icons";
import logo from "../assets/logo.png";
import { ErrorBoundary, ThemeToggle, useBackButton } from "../ui";
import DashboardHome from "./DashboardHome";
import KasirPage from "./KasirPage";
import ProductsPage from "./ProductsPage";
import CategoriesPage from "./CategoriesPage";
import BarcodePage from "./BarcodePage";
import LabelPage from "./LabelPage";
import PurchasesPage from "./PurchasesPage";
import TransactionsPage from "./TransactionsPage";
import ReportsPage from "./ReportsPage";
import CustomersPage from "./CustomersPage";
import DebtsPage from "./DebtsPage";
import UsersPage from "./UsersPage";
import SettingsPage from "./SettingsPage";
import ProfileDialog from "./ProfileDialog";

type Props = {
  user: AuthUser;
  onLogout: () => void;
  onUserChange: (user: AuthUser) => void;
};

const NAV_GROUP: Record<ModuleKey, string> = {
  dashboard: "Utama",
  kasir: "Utama",
  transaksi: "Penjualan",
  laporan: "Penjualan",
  pelanggan: "Penjualan",
  utang: "Penjualan",
  produk: "Katalog",
  kategori: "Katalog",
  barcode: "Katalog",
  label: "Katalog",
  shopping: "Pembelian",
  pengguna: "Sistem",
  pengaturan: "Sistem",
};

const NAV_GROUP_ORDER = ["Utama", "Penjualan", "Pembelian", "Katalog", "Sistem"];

export default function Dashboard({ user, onLogout, onUserChange }: Props) {
  const modules = modulesFor(user);
  const [active, setActive] = useState<ModuleKey>(modules[0].key);
  const [menuOpen, setMenuOpen] = useState(false);
  const [profileOpen, setProfileOpen] = useState(false);
  const navRef = useRef<HTMLElement | null>(null);
  useBackButton(menuOpen, () => setMenuOpen(false));

  useEffect(() => {
    if (!modules.some((module) => module.key === active)) {
      setActive(modules[0].key);
    }
  }, [modules, active]);

  const openModule = (key: ModuleKey) => {
    setActive(key);
    setMenuOpen(false);
  };

  const initials = user.name
    .split(" ")
    .map((part) => part[0])
    .slice(0, 2)
    .join("")
    .toUpperCase();

  useEffect(() => {
    const nav = navRef.current;
    const item = nav?.querySelector<HTMLElement>(".nav-item.active");
    if (!nav || !item) return;
    const navRect = nav.getBoundingClientRect();
    const itemRect = item.getBoundingClientRect();
    const overflowBottom = itemRect.bottom - navRect.bottom;
    const overflowTop = navRect.top - itemRect.top;
    if (overflowBottom > 0) nav.scrollTop += overflowBottom + 8;
    else if (overflowTop > 0) nav.scrollTop -= overflowTop + 8;
  }, [active, menuOpen]);

  useEffect(() => {
    if (!menuOpen) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setMenuOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [menuOpen]);

  const activeLabel = modules.find((module) => module.key === active)?.label ?? "";

  const groupedModules = NAV_GROUP_ORDER.map((label) => ({
    label,
    modules: modules.filter((module) => NAV_GROUP[module.key] === label),
  })).filter((group) => group.modules.length > 0);

  const page = (() => {
    switch (active) {
      case "dashboard":
        return <DashboardHome onNavigate={openModule} />;
      case "kasir":
        return <KasirPage />;
      case "produk":
        return <ProductsPage />;
      case "kategori":
        return <CategoriesPage />;
      case "barcode":
        return <BarcodePage />;
      case "label":
        return <LabelPage />;
      case "shopping":
        return <PurchasesPage />;
      case "transaksi":
        return <TransactionsPage />;
      case "laporan":
        return <ReportsPage />;
      case "pelanggan":
        return <CustomersPage />;
      case "utang":
        return <DebtsPage />;
      case "pengguna":
        return <UsersPage currentUserId={user.id} onUserChange={onUserChange} />;
      case "pengaturan":
        return <SettingsPage user={user} />;
      default:
        return <DashboardHome onNavigate={openModule} />;
    }
  })();

  return (
    <div className={`app-shell ${menuOpen ? "menu-open" : ""}`}>
      <a className="skip-link" href="#konten-utama">Lewati ke konten</a>
      {menuOpen ? (
        <button
          type="button"
          className="modal-backdrop sidebar-backdrop backdrop-dismiss"
          onClick={() => setMenuOpen(false)}
          aria-label="Tutup menu"
          tabIndex={-1}
        />
      ) : null}
      <aside id="app-sidebar" className={`sidebar ${menuOpen ? "open" : ""}`} aria-label="Menu utama">
        <div className="sidebar-head">
          <img className="brand-logo" src={logo} alt="RIZKI MOTOR" />
          <div className="brand-text">
            <strong>RIZKI MOTOR</strong>
            <span>POS &amp; Stok Bengkel</span>
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-icon sidebar-close"
            onClick={() => setMenuOpen(false)}
            aria-label="Tutup menu"
          >
            <IconX size={18} />
          </button>
        </div>

        <nav className="nav-list" aria-label="Navigasi modul" ref={navRef}>
          {groupedModules.map((group) => (
            <div className="nav-group" key={group.label}>
              <p className="nav-group-label">{group.label}</p>
              {group.modules.map((module) => {
                const Icon = ICONS[module.icon];
                return (
                  <button
                    key={module.key}
                    type="button"
                    className={`nav-item ${module.key === active ? "active" : ""}`}
                    aria-current={module.key === active ? "page" : undefined}
                    onClick={() => openModule(module.key)}
                  >
                    <Icon size={16} />
                    <span>{module.label}</span>
                  </button>
                );
              })}
            </div>
          ))}
        </nav>

        <div className="sidebar-foot">
          <ThemeToggle />
          <div className="sidebar-user">
            <button
              type="button"
              className="sidebar-user-btn"
              onClick={() => setProfileOpen(true)}
              aria-label="Buka profil saya"
            >
              <span className="avatar">
                {user.avatar ? <img src={user.avatar} alt="" /> : initials || "RM"}
              </span>
              <span className="sidebar-user-info">
                <strong>{user.name}</strong>
                <span>{ROLE_LABEL[user.role]} · @{user.username}</span>
              </span>
            </button>
            <button type="button" className="logout-btn" onClick={onLogout} title="Keluar" aria-label="Keluar">
              <IconLogout size={15} />
            </button>
          </div>
        </div>
      </aside>

      <div className="content">
        <div className="mobile-bar">
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            onClick={() => setMenuOpen(true)}
            aria-label="Buka menu"
            aria-expanded={menuOpen}
            aria-controls="app-sidebar"
          >
            <IconMenu size={18} />
          </button>
          <img className="brand-logo brand-logo-sm" src={logo} alt="" />
          <div className="mobile-brand">
            <strong>RIZKI MOTOR</strong>
            <span>{activeLabel}</span>
          </div>
          <div className="avatar avatar-sm" aria-hidden="true">
          {user.avatar ? <img src={user.avatar} alt="" /> : initials || "RM"}
        </div>
        </div>
        <main className="page-scroll" id="konten-utama">
          <ErrorBoundary key={active}>{page}</ErrorBoundary>
        </main>
      </div>
      <ProfileDialog
        open={profileOpen}
        user={user}
        onClose={() => setProfileOpen(false)}
        onSaved={onUserChange}
      />
    </div>
  );
}