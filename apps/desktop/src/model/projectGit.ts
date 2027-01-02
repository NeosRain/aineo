export type GitStatus = {
  branch: string;
  detached: boolean;
  initial: boolean;
  upstream: string | null;
  ahead: number | null;
  behind: number | null;
  changed: number;
  conflicts: number;
  files: { path: string; code: string }[];
};
export type GitRow = { id: string; name: string; status: GitStatus | null; error: string | null };

export const filters = ["全部", "未提交", "未推送", "落后", "无上游", "异常"] as const;
export type Filter = (typeof filters)[number];

export function matches(row: GitRow, filter: Filter) {
  const s = row.status;
  switch (filter) {
    case "全部":
      return true;
    case "未提交":
      return !!s?.changed;
    case "未推送":
      return !!s?.ahead;
    case "落后":
      return !!s?.behind;
    case "无上游":
      return !!s && !s.upstream && !s.detached;
    case "异常":
      return !!row.error || (!!s && (s.conflicts > 0 || s.detached || (!!s.upstream && s.ahead === null)));
  }
}

export function syncLabel(s: GitStatus) {
  if (s.detached) return "分离 HEAD";
  if (s.initial) return "尚无提交";
  if (!s.upstream) return "未设置上游";
  if (s.ahead === null || s.behind === null) return "上游记录不可用";
  return (
    [s.ahead && "未推送 " + s.ahead, s.behind && "落后 " + s.behind].filter(Boolean).join(" · ") ||
    "与上游记录一致"
  );
}

export function fileLabel(code: string) {
  if (code === "??") return "未跟踪";
  if (code.includes("U") || code === "AA" || code === "DD") return "冲突";
  const kind: Record<string, string> = {
    M: "修改",
    A: "新增",
    D: "删除",
    R: "重命名",
    C: "复制",
    T: "类型变化",
  };
  return [
    code[0] !== "." && "已暂存" + (kind[code[0]] ?? ""),
    code[1] !== "." && "未暂存" + (kind[code[1]] ?? ""),
  ]
    .filter(Boolean)
    .join(" · ");
}
