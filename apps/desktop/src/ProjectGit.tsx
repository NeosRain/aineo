import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { poll } from "./poll";
import { filters, matches, syncLabel, fileLabel, type Filter, type GitRow } from "./model/projectGit";

type Props = { project?: string; open?: (id: string) => void };
export function ProjectGit({ project, open }: Props) {
  const [rows, setRows] = useState<GitRow[]>([]);
  const [filter, setFilter] = useState<Filter>("全部");
  const [refresh, reload] = useState(0);
  const [loading, setLoading] = useState(true);
  const [time, setTime] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    let live = true;
    const stop = poll(async () => {
      setLoading(true);
      try {
        const result = await invoke<GitRow[]>("project_git", { project: project ?? null });
        if (live) {
          setRows(result);
          setError("");
          setTime(new Date().toLocaleTimeString());
        }
      } catch (e) {
        if (live) setError(String(e));
      } finally {
        if (live) setLoading(false);
      }
      return 60000;
    });
    return () => {
      live = false;
      stop();
    };
  }, [project, refresh]);
  const priority = (row: GitRow) =>
    row.status?.conflicts
      ? 0
      : row.status?.changed
        ? 1
        : row.status?.ahead
          ? 2
          : row.status?.behind
            ? 3
            : row.status
              ? 4
              : 5;
  const visible = rows.filter((row) => matches(row, filter)).sort((a, b) => priority(a) - priority(b));
  return (
    <section className="ph-stack">
      <div className="ph-row">
        {project ? (
          <h2>Git</h2>
        ) : (
          filters.map((f) => (
            <button key={f} aria-pressed={filter === f} onClick={() => setFilter(f)}>
              {f} · {rows.filter((row) => matches(row, f)).length}
            </button>
          ))
        )}
        <button className="ph-end" disabled={loading} onClick={() => reload((n) => n + 1)}>
          {loading ? "读取中…" : "刷新 Git"}
        </button>
      </div>
      {error && <p role="alert">{error}</p>}
      {time && <small>{time} · 当前分支对比本地上游记录，每分钟刷新。远端新提交需先在 Git 中获取。</small>}
      {!loading && !error && !visible.length && (
        <small>{rows.length ? "此筛选下没有项目。" : "暂无项目"}</small>
      )}
      {visible.map((row) => (
        <Repo key={row.id} row={row} open={open} />
      ))}
    </section>
  );
}

function Repo({ row, open }: { row: GitRow; open?: Props["open"] }) {
  const s = row.status;
  return (
    <div className="ph-box ph-stack">
      <div className="ph-row">
        {open && (
          <button className="ph-link" onClick={() => open(row.id)}>
            {row.name}
          </button>
        )}
        {s ? (
          <>
            <code>{s.detached ? "HEAD" : s.branch}</code>
            {s.upstream && <small>→ {s.upstream}</small>}
            {s.conflicts > 0 && <strong className="problem">冲突 {s.conflicts}</strong>}
            <strong className={s.ahead ? "ph-git-pending" : "ph-end"}>{syncLabel(s)}</strong>
          </>
        ) : (
          <small className={row.error ? "problem" : ""}>{row.error || "此目录没有 Git 仓库"}</small>
        )}
      </div>
      {s &&
        (s.changed ? (
          <details>
            <summary>未提交 {s.changed} 项 · 查看文件</summary>
            {s.files.map((file, i) => (
              <div className="ph-row ph-git-file" key={i}>
                <small>{fileLabel(file.code)}</small>
                <code>{file.path}</code>
              </div>
            ))}
            {s.changed > s.files.length && <small>显示前 {s.files.length} 项，未跟踪目录按一项统计。</small>}
          </details>
        ) : (
          <small>工作区干净</small>
        ))}
    </div>
  );
}
