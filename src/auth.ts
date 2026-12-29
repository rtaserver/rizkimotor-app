import { invoke } from "@tauri-apps/api/core";

export type Role = "owner" | "admin" | "pegawai";

export type AuthUser = {
  id: number;
  username: string;
  name: string;
  role: Role;
  active: boolean;
  /** Foto profil sebagai data URL. Kosong berarti memakai inisial. */
  avatar?: string | null;
  /** Kunci modul yang boleh dibuka, dihitung server dari kebijakan peran. */
  modules: string[];
};

export type AuthStatus = {
  needsSetup: boolean;
  requiresSync: boolean;
  user: AuthUser | null;
};

export type NewUser = {
  name: string;
  username: string;
  password: string;
  role: Exclude<Role, "owner">;
};

export type UpdateUser = {
  name: string;
  username: string;
  role: Role;
  password: string;
};

export const ROLE_LABEL: Record<Role, string> = {
  owner: "Owner",
  admin: "Admin",
  pegawai: "Pegawai",
};

export type ModuleKey =
  | "dashboard"
  | "kasir"
  | "produk"
  | "kategori"
  | "barcode"
  | "label"
  | "shopping"
  | "transaksi"
  | "laporan"
  | "pelanggan"
  | "utang"
  | "pengguna"
  | "pengaturan";

export type Module = {
  key: ModuleKey;
  label: string;
  icon: IconName;
};

export type IconName =
  | "dashboard"
  | "cart"
  | "package"
  | "tag"
  | "barcode"
  | "label"
  | "shopping"
  | "receipt"
  | "users"
  | "customer"
  | "wallet"
  | "chart"
  | "settings";

// Tampilan menu. Peran yang boleh membuka tiap modul TIDAK ada di sini:
// server mengirim daftar kuncinya di `AuthUser.modules`, jadi menu selalu
// sama dengan penjaga perintah di `src-tauri/src/auth.rs`.
export const MODULES: Module[] = [
  { key: "dashboard", label: "Dashboard", icon: "dashboard" },
  { key: "kasir", label: "POS / Kasir", icon: "cart" },
  { key: "produk", label: "Produk", icon: "package" },
  { key: "kategori", label: "Kategori", icon: "tag" },
  { key: "barcode", label: "Cetak Barcode", icon: "barcode" },
  { key: "label", label: "Cetak Label", icon: "label" },
  { key: "shopping", label: "Daftar Belanja", icon: "shopping" },
  { key: "transaksi", label: "Transaksi", icon: "receipt" },
  { key: "laporan", label: "Laporan", icon: "chart" },
  { key: "pelanggan", label: "Pelanggan", icon: "customer" },
  { key: "utang", label: "Utang Piutang", icon: "wallet" },
  { key: "pengguna", label: "Pengguna", icon: "users" },
  { key: "pengaturan", label: "Pengaturan", icon: "settings" },
];

/// Menu yang boleh dibuka pengguna ini, sesuai kebijakan server.
export const modulesFor = (user: AuthUser) =>
  MODULES.filter((module) => user.modules.includes(module.key));

export const authApi = {
  status: () => invoke<AuthStatus>("auth_status"),
  setupOwner: (name: string, username: string, password: string) =>
    invoke<AuthUser>("setup_owner", { name, username, password }),
  login: (username: string, password: string, remember: boolean) =>
    invoke<AuthUser>("login", { username, password, remember }),
  updateMyAvatar: (avatar: string | null) =>
    invoke<AuthUser>("update_my_avatar", { avatar }),
  logout: () => invoke<void>("logout"),
  listUsers: () => invoke<AuthUser[]>("list_users"),
  createUser: (input: NewUser) => invoke<AuthUser>("create_user", { input }),
  updateUser: (id: number, input: UpdateUser) =>
    invoke<AuthUser>("update_user", { id, input }),
  setUserActive: (id: number, active: boolean) =>
    invoke<void>("set_user_active", { id, active }),
  changeMyPassword: (oldPassword: string, newPassword: string) =>
    invoke<void>("change_my_password", { oldPassword, newPassword }),
};