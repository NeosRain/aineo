import { t } from "../i18n";

export type AppUpdate = { id: string; from: string; to: string };
export type UpdateReport = {
  checked_at: string;
  apps: AppUpdate[];
  aineo: { current: string; latest: string } | null;
  error: string | null;
};
export type UpdateResult = { ok: true; version: string } | { ok: false; error: string };

export function updateTarget(apps: AppUpdate[], id: string, version: string) {
  return apps.find(item => item.id === id && item.from === version)?.to;
}

export function resultMessage(result: UpdateResult) {
  return result.ok ? t("selfUpdated") + result.version : t("selfUpdateFailed") + result.error;
}
