import { t } from "../i18n";

export type Summary = { id: string; name: string; kind: string; is_default: boolean };
export type Connection = Summary & { base_url: string; model: string | null; has_key: boolean };

export function apiOptions(connections: Summary[], kinds: string[] = []) {
  const accepts = (c: Summary) => !kinds.length || kinds.includes(c.kind);
  const current = connections.find(c => c.is_default);
  const name = current ? current.name + (accepts(current) ? "" : " · " + t("incompatible")) : t("unset");
  return [
    { value: "default", label: t("apiFollow").replace("{name}", () => name) },
    ...connections.filter(accepts).map(c => ({ value: c.id, label: c.name })),
    { value: "none", label: t("noApi") },
  ];
}
