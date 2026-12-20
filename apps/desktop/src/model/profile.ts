export type Status = "change" | "same" | "skip";
export type Row = {
  key: string; label: string; current: unknown; wanted: unknown;
  status: Status; reason?: string;
};

export function rowStyle(status: Status, reason?: string) {
  switch (status) {
    case "change": return { fontWeight: 600, text: "更改" };
    case "same": return { opacity: 0.6, text: "相同" };
    case "skip": return { text: "跳过 · " + reason };
  }
}

export function applyLabel(statuses: Status[]) {
  const count = statuses.filter(status => status === "change").length;
  return count ? `套用 ${count} 项` : "无需套用";
}
