import { t } from "../i18n";
import type { CatalogApp, Listing } from "./catalog";

export type Link = { kind: "install" | "open"; id: string } | { kind: "invalid" };
type Decision = { kind: "message"; text: string } | { kind: "detail" | "installed"; id: string }
  | { kind: "confirm"; app: CatalogApp };

export function decide(link: Link, listing: Listing | undefined, registered: string[]): Decision {
  if (link.kind === "invalid") return { kind: "message", text: t("invalidLink") };
  const id = link.id;
  if (link.kind === "open") {
    return registered.includes(id) ? { kind: "detail", id } : { kind: "message", text: t("notInstalled") };
  }
  const app = listing?.apps.find(item => item.id === id);
  if (!app) return { kind: "message", text: t("missingCatalogApp") };
  if (app.status !== "available" || registered.includes(id)) return { kind: "installed", id };
  return { kind: "confirm", app };
}
