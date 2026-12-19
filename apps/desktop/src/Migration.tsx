import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n";
import { migrationButton, type MigrationPlan } from "./model/migrate";

type Notice = { notify: (text: string) => void };
type Stage = "migrate" | "restore" | "remove";
const commands = { migrate: "migrate_app", restore: "restore_migration", remove: "remove_old" };
const labels = { migrate: "migrate", restore: "restoreMigration", remove: "removeOld" } as const;
const pending = { migrate: "migrating", restore: "restoring", remove: "removing" } as const;

function Summary({ plan: p, stage }: { plan: MigrationPlan; stage: Stage }) {
  const back = stage === "restore";
  const admin = stage === "remove" ? p.remove_needs_admin : p.needs_admin;
  const changes = [
    [t("links"), p.shortcuts],
    [t("tasks"), p.tasks.map(([a, b]) => back ? b + " → " + a : a + " → " + b)],
    [t("autostart"), p.run_keys],
    [t("components"), p.com.map(c => c.dll)],
  ] as const;
  return <>
    {stage === "remove" ? <p>{p.from}</p> : <>
      <p>{t(back ? "restoreMigrationHint" : "migrationHint")}</p>
      <p>{back ? p.to : p.from}<br/>→ {back ? p.from : p.to}</p>
      {changes.map(([label, items]) => items.length > 0 && <section key={label}>
        <h3>{label}</h3>{items.map(item => <div key={item}>{item}</div>)}
      </section>)}
    </>}
    <p>{t(admin ? "admin" : "noAdmin")}</p>
  </>;
}

export function Migration({ id, busy, running, revision, changed, notify }: Notice & {
  id: string; busy: boolean; running: boolean; revision: number; changed: () => void;
}) {
  const [plan, setPlan] = useState<MigrationPlan>();
  const [stage, setStage] = useState<Stage>();
  const [error, setError] = useState("");
  const [working, setWorking] = useState(false);
  useEffect(() => {
    let active = true;
    setPlan(undefined);
    setError("");
    invoke<MigrationPlan>("plan_migration", { id }).then(p => {
      if (active) setPlan(p);
    }).catch(e => { if (active) setError(String(e)); });
    return () => { active = false; };
  }, [id, running, revision]);

  function close() {
    if (working) return;
    if (stage === "remove") changed();
    setStage(undefined);
    setError("");
  }
  async function execute(step: Stage) {
    setWorking(true);
    setError("");
    try {
      const result = await invoke<MigrationPlan | null>(commands[step], { id });
      if (step === "migrate" && result) {
        setPlan(result);
        setStage("remove");
      } else {
        setStage(undefined);
        changed();
        notify(t("done"));
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setWorking(false);
    }
  }

  const button = migrationButton({ ...plan, reason: running ? t("stopFirst") : plan?.reason });
  const action = button.action === "restore" ? "restore" : "migrate";
  return <>
    <span className="migration-control">
      {plan?.migrated_from && <span>{t("migratedFrom") + " " + plan.migrated_from}</span>}
      <span title={button.title || (!plan && error) || undefined}>
        <button disabled={!plan || busy || button.disabled} onClick={() => setStage(action)}>
          {plan || error ? t(labels[action]) : t("loading")}
        </button>
      </span>
      {!stage && error && <div role="alert">{error}</div>}
      {stage && plan && <dialog className="migration" ref={el => { if (el && !el.open) el.showModal(); }}
        onCancel={e => { e.preventDefault(); close(); }}>
        <h2>{t(stage === "remove" ? "removeQuestion" : labels[stage])}</h2>
        <Summary plan={plan} stage={stage}/>
        {working && <p role="status"><progress/> {t(pending[stage])}</p>}
        {error && <div role="alert">{error}</div>}
        <footer>
          <button disabled={working} onClick={close}>{t(stage === "remove" ? "retain" : "cancel")}</button>
          <button className={stage === "remove" ? "danger" : "primary"}
            disabled={working || busy || running} onClick={() => execute(stage)}>{t(labels[stage])}</button>
        </footer>
      </dialog>}
    </span>
  </>;
}

export function Teardown({ notify }: Notice) {
  const [restore, select] = useState<boolean>();
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  async function confirm() {
    setWorking(true);
    setError("");
    try {
      const path = await invoke<string | null>("teardown", { restore });
      notify(path ? t("noteAt") + path : t("keepAllHint"));
      select(undefined);
    } catch (e) {
      setError(String(e));
    } finally {
      setWorking(false);
    }
  }
  return <section><h3>{t("teardown")}</h3>
    {[false, true].map(back => <div className="setting-row" key={String(back)}>
      <div className="setting-label">{t(back ? "restoreAllHint" : "keepAllHint")}</div>
      <button onClick={() => { setError(""); select(back); }}>{t(back ? "restoreAll" : "keepAll")}</button>
    </div>)}
    {restore !== undefined && <dialog className="migration" ref={el => { if (el && !el.open) el.showModal(); }}
      onCancel={e => { if (working) e.preventDefault(); else select(undefined); }}>
      <h2>{t(restore ? "restoreAll" : "keepAll")}</h2>
      <p>{t(restore ? "restoreAllHint" : "keepAllHint")}</p>
      {working && <progress/>}
      {error && <div role="alert">{error}</div>}
      <footer>
        <button disabled={working} onClick={() => select(undefined)}>{t("cancel")}</button>
        <button disabled={working} className="primary" onClick={confirm}>{t("confirm")}</button>
      </footer>
    </dialog>}
  </section>;
}
