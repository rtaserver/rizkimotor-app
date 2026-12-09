import { invoke } from "@tauri-apps/api/core";

export type BackupEntry = {
  name: string;
  createdAt: string;
  sizeBytes: number;
};

export const backupApi = {
  list: () => invoke<BackupEntry[]>("backup_list"),
  create: () => invoke<BackupEntry>("backup_create"),
  restore: (name: string) => invoke<void>("backup_restore", { name }),
};

export function formatBytes(bytes: number) {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}
