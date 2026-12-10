import { invoke } from "@tauri-apps/api/core";

export type DatabaseMode = "local" | "supabase" | "sheets" | "firestore";

export type DatabaseSyncStatus = {
 state: string;
 lastSync: string | null;
 pending: number;
 failed: number;
 lastError: string | null;
 schemaReady: boolean;
 realtime: "off" | "connecting" | "connected" | "reconnecting" | "error";
 realtimeError: string | null;
};

export type SyncFailureSummary = {
 message: string;
 count: number;
};

export type DatabaseStatus = {
 configured: boolean;
 mode: DatabaseMode;
 storeId: string;
 storeName: string;
 deviceId: string;
 deviceName: string;
 deviceCode: string;
 supabaseUrl: string;
 hasKey: boolean;
 sheetsUrl: string;
 hasSheetsToken: boolean;
 firebaseProject: string;
 firebaseEmail: string;
 hasFirebaseApiKey: boolean;
 joined: boolean;
 sync: DatabaseSyncStatus;
};

export type DatabaseConfigView = {
 mode: DatabaseMode;
 supabaseUrl: string;
 supabaseKey: string;
 sheetsUrl: string;
 sheetsToken: string;
 firebaseProject: string;
 firebaseApiKey: string;
 firebaseEmail: string;
 firebasePassword: string;
 storeId: string;
 storeName: string;
 deviceId: string;
 deviceName: string;
};

export type DatabaseTestResult = {
 ok: boolean;
 schemaReady: boolean;
 message: string;
 projectRef: string;
 // ID toko yang benar-benar diuji; kosong jika tes membuat toko baru.
 storeId: string;
};

export type DatabaseTestInput = {
 mode: DatabaseMode;
 supabaseUrl?: string;
 supabaseKey?: string;
 sheetsUrl?: string;
 sheetsToken?: string;
 firebaseProject?: string;
 firebaseApiKey?: string;
 firebaseEmail?: string;
 firebasePassword?: string;
 storeId?: string;
 allowEmpty?: boolean;
};

export type DatabaseSaveInput = {
 mode: DatabaseMode;
 supabaseUrl?: string;
 supabaseKey?: string;
 sheetsUrl?: string;
 sheetsToken?: string;
 firebaseProject?: string;
 firebaseApiKey?: string;
 firebaseEmail?: string;
 firebasePassword?: string;
 storeId?: string;
 storeName?: string;
};

export const databaseApi = {
 status: () => invoke<DatabaseStatus>("database_status"),
 config: () => invoke<DatabaseConfigView>("database_config"),
 test: (input: DatabaseTestInput) => invoke<DatabaseTestResult>("database_test", { input }),
 save: (input: DatabaseSaveInput) => invoke<DatabaseStatus>("database_save", { input }),
 syncNow: () => invoke<DatabaseStatus>("database_sync_now"),
 syncFailures: () => invoke<SyncFailureSummary[]>("database_sync_failures"),
 retryFailed: () => invoke<DatabaseStatus>("database_retry_failed"),
 schemaSql: () => invoke<string>("database_schema_sql"),
};

export const syncLabel = (status: DatabaseSyncStatus) => {
 if (status.state === "syncing") return "Menyinkronkan...";
 if (status.state === "offline") return "Offline — data menunggu koneksi";
 if (status.state === "error") return "Perlu perhatian";
 if (status.pending > 0) return `${status.pending} perubahan menunggu`;
 return "Tersinkron";
};

export const onlineLabel = (mode: DatabaseMode) => {
 if (mode === "sheets") return "Google Sheets online";
 if (mode === "firestore") return "Firestore online";
 if (mode === "supabase") return "Supabase online";
 return "SQLite lokal";
};
