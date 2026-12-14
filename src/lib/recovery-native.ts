import { invoke } from "@tauri-apps/api/core";

export interface RecoveryRecord {
  id: string;
  originalPath: string;
  stagingPath: string;
  recoveryDirectory: string;
  archivePath: string;
  state: "staged" | "recycled" | "restored" | "original-retained" | "attention" | "uncertain" | "journal-error";
  message: string;
  canRestore: boolean;
  shellItem?: string | null;
  recycledPath?: string | null;
}

export const getRecoveryRecords = () => invoke<RecoveryRecord[]>("get_recovery_records");
/** Opens record details in the app, without launching a shell or replaying cleanup. */
export const openRecovery = (id: string) => invoke<RecoveryRecord>("open_recovery", { id });
export const restoreRecovery = (id: string) => invoke<RecoveryRecord>("restore_recovery", { id });
