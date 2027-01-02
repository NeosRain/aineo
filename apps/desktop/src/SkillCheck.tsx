import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type Item = { name: string; source: string; codex: string; claude: string };
type Report = { managed: boolean; cli_warning: string | null; filled: number; items: Item[] };

function available(row: Item) {
  return row.source === "内置" || row.source === "就绪";
}

export function SkillCheck({ project, revision }: { project: string; revision: number }) {
  const [report, setReport] = useState<Report>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function check(fill: boolean) {
    setBusy(true);
    setError("");
    try {
      setReport(await invoke<Report>("project_skills", { project, fillRevision: fill ? revision : null }));
    } catch (e) {
      setReport(undefined);
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  const ready = report?.items.filter(
    (row) => available(row) && row.codex === "就绪" && row.claude === "就绪",
  ).length;
  const missing = report?.items.some(
    (row) => available(row) && (row.codex === "缺失" || row.claude === "缺失"),
  );
  return (
    <div className="ph-stack">
      <div className="ph-row">
        <button disabled={busy} onClick={() => check(false)}>
          {busy ? "检查中…" : report ? "重新检查" : "检查 Skill"}
        </button>
        {report && (
          <>
            <strong>
              文件就绪 {ready} / {report.items.length}
            </strong>
            {report.managed && missing && (
              <button className="primary" disabled={busy} onClick={() => check(true)}>
                补齐缺失入口
              </button>
            )}
            {report.filled > 0 && <small role="status">已补齐 {report.filled} 个入口</small>}
            <button disabled={busy} className="ph-link ph-end" onClick={() => setReport(undefined)}>
              收起
            </button>
          </>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
      {report && (
        <>
          {report.cli_warning && <small role="alert">{report.cli_warning}</small>}
          {!report.managed && <small>此目录仅检查。自动补齐适用于保留开工指引的 NeoFlow 新项目。</small>}
          <div className="ph-skill-check">
            <strong>Skill</strong>
            <strong>原件</strong>
            <strong>Codex</strong>
            <strong>Claude</strong>
            {report.items.map((row) => (
              <SkillRow key={row.name} row={row} />
            ))}
          </div>
          <small>
            仅核对本项目直接关联的 Skill 文件。已改动的入口由你维护，原件缺失时请在元工具中心重新登记并关联。
          </small>
        </>
      )}
    </div>
  );
}

function SkillRow({ row }: { row: Item }) {
  return (
    <>
      <span>{row.name}</span>
      {[row.source, row.codex, row.claude].map((value, index) => (
        <span key={index} className={value === "内置" || value === "就绪" ? "" : "problem"}>
          {value}
        </span>
      ))}
    </>
  );
}
