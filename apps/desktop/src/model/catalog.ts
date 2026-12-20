import { t } from "../i18n";

type Status = "available" | "installed" | "updatable";
type Searchable = {
  id: string;
  name: string;
  description: string;
  category: string | null;
  tags: string[];
  repo: string;
};
export type CatalogApp = Searchable & { status: Status; manifest_sha256: string };
export type Listing = {
  apps: CatalogApp[];
  stale: boolean;
  errors: { folder: string; reason: string }[];
};

export function filterCatalog<T extends Searchable>(apps: T[], query: string, category: string) {
  const term = query.trim().toLowerCase();
  return apps.filter(app => (!category || app.category === category) &&
    [app.id, app.name, app.description, app.repo, app.category ?? "", ...app.tags]
      .some(value => value.toLowerCase().includes(term)));
}

export function statusLabel(status: Status) {
  return t(status === "available" ? "install" : status === "installed" ? "alreadyInstalled" : "update");
}
