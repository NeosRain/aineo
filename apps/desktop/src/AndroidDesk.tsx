import { useState, useEffect, useRef, type PointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Phone20Regular, Camera20Regular } from "@fluentui/react-icons";
import { mirror } from "./androidStream";
import { poll } from "./poll";
import { point, feedback, paint, type Point, type Source, type Mark } from "./model/android";
import type { Board } from "./model/projects";
import { AndroidSend } from "./AndroidSend";
import { annotatedText, changeProject, regionBounds } from "./model/android";
import { AndroidCompare } from "./AndroidCompare";
import { ExperienceEditor } from "./Experience";
import { aligned, copyFrame, sameTarget } from "./model/androidCompare";
import "./android.css";

type Device = { serial: string; transport: number; model: string; state: string };
type Shot = {
  connection: string;
  id: string;
  projectId: string;
  source: Source;
  base: HTMLCanvasElement;
  marks: Mark[];
  note: string;
};
type Props = { notify: (text: string) => void; focus: string };
const key = (d: Device) => d.serial + ":" + d.transport;
const available = (d: Device) => d.state === "device" && d.transport > 0;

export function AndroidDesk({ focus, notify }: Props) {
  const [devices, setDevices] = useState<Device[]>([]);
  const [board, setBoard] = useState<Board>();
  const [project, setProject] = useState("");
  const [selected, select] = useState("");
  const [error, setError] = useState("");
  const [refresh, reload] = useState(0);
  const [shot, freeze] = useState<Shot>();
  const [baseline, setBaseline] = useState<{
    projectId: string;
    connection: string;
    base: HTMLCanvasElement;
    notes: string;
  }>();
  const [captureDraft, setCaptureDraft] = useState<{ pictures: string[]; notes: string }>();
  const [after, setAfter] = useState<HTMLCanvasElement>();
  const before = baseline && sameTarget(baseline, project, selected) ? baseline.base : undefined;
  const comparing = !!before && !!after;
  function clearBaseline() {
    setCaptureDraft(undefined);
    setBaseline(undefined);
    setAfter(undefined);
  }
  useEffect(clearBaseline, [project, selected]);
  const [history, save] = useState<Shot[]>([]);
  const [ready, setReady] = useState(false);
  const [failure, fail] = useState("");
  const [tool, setTool] = useState<Mark["kind"]>("圈选");
  const [region, setRegion] = useState<{ mark: Mark; x: number; y: number; quick: boolean }>();
  const [label, setLabel] = useState("");
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const canvas = useRef<HTMLCanvasElement>(null);
  const stream = useRef<ReturnType<typeof mirror> | undefined>(undefined);
  const lastFrame = useRef<VideoFrame | undefined>(undefined);
  const frozen = useRef(false);
  const [fallback, compatibility] = useState("");
  const [visible, setVisible] = useState(!document.hidden);
  const drag = useRef<{ start: Point; time: number; id: number; quick: boolean } | undefined>(undefined);
  const device = devices.find((d) => key(d) === selected && available(d));
  const projects = board?.projects.filter((p) => p.stage !== "archived") ?? [];
  const name = projects.find((p) => p.id === project)?.name ?? "临时调试";
  useEffect(() => {
    if (!focus || focus === project) return;
    const next = changeProject(focus, shot, history);
    save(next.history);
    freeze(next.shot);
    setProject(focus);
    setRegion(undefined);
    setText("");
    setLabel("");
  }, [focus]);
  useEffect(() => {
    let live = true;
    const stop = poll(async () => {
      const [list, data] = await Promise.allSettled([
        invoke<Device[]>("android_devices"),
        invoke<Board>("project_board"),
      ]);
      if (!live) return;
      const rows = list.status === "fulfilled" ? list.value : [];
      setDevices(rows);
      if (data.status === "fulfilled") setBoard(data.value);
      setError([list, data].flatMap((r) => (r.status === "rejected" ? [String(r.reason)] : [])).join(" · "));
      if (selected && !rows.some((d) => key(d) === selected && available(d))) {
        select("");
        setReady(false);
        fail("设备连接已变化，请重新选择。");
      }
      return 3000;
    });
    return () => {
      live = false;
      stop();
    };
  }, [refresh, selected]);

  useEffect(() => {
    const update = () => setVisible(!document.hidden);
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
  function display(frame: VideoFrame) {
    const el = canvas.current!;
    if (el.width !== frame.displayWidth || el.height !== frame.displayHeight) {
      drag.current = undefined;
      el.width = frame.displayWidth;
      el.height = frame.displayHeight;
    }
    el.getContext("2d")!.drawImage(frame, 0, 0);
    setReady(true);
  }
  useEffect(() => {
    compatibility("");
    setReady(false);
    if (!device || !visible) return;
    stream.current = mirror(
      device,
      (frame) => {
        lastFrame.current?.close();
        lastFrame.current = frame.clone();
        if (!frozen.current) display(frame);
      },
      (reason) => {
        stream.current = undefined;
        setReady(false);
        drag.current = undefined;
        compatibility(reason);
      },
    );
    return () => {
      stream.current?.stop();
      stream.current = undefined;
      lastFrame.current?.close();
      lastFrame.current = undefined;
    };
  }, [selected, visible]);
  useEffect(() => {
    const el = canvas.current!;
    frozen.current = !!shot;
    // 右键按下即冻结，后续拖动仍属于同一次手势。
    if (!shot || !drag.current?.quick) drag.current = undefined;
    if (shot) {
      el.width = shot.source.width;
      el.height = shot.source.height;
      paint(el, shot.base, shot.marks);
      return;
    }
    if (!fallback && lastFrame.current) {
      display(lastFrame.current);
      return;
    }
    setReady(false);
    el.width = 1;
    el.height = 1;
    if (!device || !fallback || !visible || stream.current) return;
    let live = true;
    const stop = poll(async () => {
      try {
        const bytes = await invoke<ArrayBuffer>("android_frame", { target: device });
        if (!live) return;
        const frame = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
        if (live) {
          if (el.width !== frame.width || el.height !== frame.height) {
            drag.current = undefined;
            el.width = frame.width;
            el.height = frame.height;
          }
          el.getContext("2d")!.drawImage(frame, 0, 0);
          setReady(true);
        }
        frame.close();
      } catch (e) {
        if (live) {
          fail(String(e));
          select("");
          setReady(false);
        }
        return;
      }
      return 160;
    });
    return () => {
      live = false;
      stop();
    };
  }, [selected, shot, fallback, visible]);

  function capture() {
    const el = canvas.current;
    if (!el || !device || !ready || shot || (drag.current && !drag.current.quick)) return;
    if (comparing) return;
    const base = copyFrame(el);
    freeze({
      connection: selected,
      id: crypto.randomUUID(),
      projectId: project,
      base,
      source: {
        project: name,
        serial: device.serial,
        model: device.model || "Android",
        time: new Date().toLocaleString(),
        width: el.width,
        height: el.height,
        version: "",
      },
      marks: [],
      note: "",
    });
    setTool("框选");
    setLabel("");
  }
  useEffect(() => {
    function shortcut(e: KeyboardEvent) {
      if (e.ctrlKey && e.shiftKey && e.code === "KeyS") {
        e.preventDefault();
        capture();
      }
    }
    window.addEventListener("keydown", shortcut);
    return () => window.removeEventListener("keydown", shortcut);
  });
  async function send(
    action:
      | { kind: "text"; text: string }
      | { kind: "back" | "home" | "enter" | "delete" }
      | { kind: "tap" | "swipe"; x: number; y: number; end_x?: number; end_y?: number; ms?: number },
  ) {
    if (!device || !ready || busy || shot) return;
    if (stream.current) {
      if (action.kind === "text") stream.current.paste(action.text);
      else if (action.kind !== "tap" && action.kind !== "swipe") {
        const codes = { back: 4, home: 3, enter: 66, delete: 67 } as const;
        stream.current.key(codes[action.kind]);
      }
      return;
    }
    setBusy(true);
    try {
      await invoke("android_input", { target: device, action });
    } catch (e) {
      notify(String(e));
    } finally {
      setBusy(false);
    }
  }
  function position(e: PointerEvent<HTMLCanvasElement>) {
    const el = e.currentTarget;
    return point(el.getBoundingClientRect(), el.width, el.height, e.clientX, e.clientY);
  }
  function cancelRegion() {
    setRegion(undefined);
    if (region?.quick) freeze(undefined);
    else if (shot) paint(canvas.current!, shot.base, shot.marks);
  }
  function gesture(e: PointerEvent<HTMLCanvasElement>, finish: boolean) {
    const current = drag.current;
    if (!current || current.id !== e.pointerId) return;
    const { start, time } = current;
    const end = position(e);
    if (finish) drag.current = undefined;
    if (shot) {
      const coords =
        tool === "框选" ? regionBounds(start, end, shot.source.width, shot.source.height) : { start, end };
      const mark = { kind: tool, ...coords, text: tool === "文字" ? label : "" };
      const marks = [...shot.marks, mark];
      paint(e.currentTarget, shot.base, marks);
      if (finish && tool === "框选") {
        const bounds = e.currentTarget.parentElement!.getBoundingClientRect();
        setRegion({
          mark,
          quick: current.quick,
          x: Math.max(5, Math.min(bounds.width - 242, e.clientX - bounds.left)),
          y: Math.max(5, Math.min(bounds.height - 136, e.clientY - bounds.top + 10)),
        });
      } else if (finish) freeze({ ...shot, marks });
    } else if (stream.current && !current.quick) {
      stream.current.touch(finish ? "up" : "move", end, e.currentTarget);
    } else if (finish && !current.quick) {
      const ms = Math.round(performance.now() - time);
      const tap = Math.hypot(start.x - end.x, start.y - end.y) < 12 && ms < 500;
      void send(
        tap
          ? { kind: "tap", ...start }
          : { kind: "swipe", ...start, end_x: end.x, end_y: end.y, ms: Math.min(ms, 2000) },
      );
    }
  }
  async function output(mode: "图文" | "文字" | "保存") {
    if (!shot) return;
    const description = feedback(shot.source, annotatedText(shot.note, shot.marks));
    try {
      if (mode === "文字") await navigator.clipboard.writeText(description);
      else {
        const png = await new Promise<Blob>((resolve, reject) =>
          canvas.current!.toBlob((b) => (b ? resolve(b) : reject(Error("截图编码失败")))),
        );
        if (mode === "保存") {
          const link = document.createElement("a");
          link.href = URL.createObjectURL(png);
          link.download = "NeoFlow-" + Date.now() + ".png";
          link.click();
          setTimeout(() => URL.revokeObjectURL(link.href), 30000);
        } else {
          await navigator.clipboard.write([
            new ClipboardItem({
              "image/png": png,
              "text/plain": new Blob([description], { type: "text/plain" }),
            }),
          ]);
        }
      }
      notify(
        mode === "保存"
          ? "已请求保存 PNG"
          : mode === "文字"
            ? "已复制反馈文字"
            : "已复制图文。若只粘贴出图片，可再复制文字。",
      );
    } catch (e) {
      notify("导出失败，请尝试保存图片或手动复制文字。" + String(e));
    }
  }
  function resume() {
    save(changeProject(null, shot, history).history);
    setRegion(undefined);
    setReady(false);
    freeze(undefined);
  }
  const disabled = !ready || busy;
  function pin() {
    if (!device || !canvas.current || drag.current) return;
    if (shot ? !sameTarget(shot, project, selected) : disabled) return;
    setBaseline({
      projectId: project,
      connection: selected,
      base: shot?.base ?? copyFrame(canvas.current),
      notes: shot ? annotatedText(shot.note, shot.marks) : "",
    });
    notify("已固定改前画面，修改后点「对比当前」");
  }
  function compare() {
    const el = canvas.current;
    if (!before || !el || disabled || shot || drag.current) return;
    if (!aligned(before, el)) {
      notify("方向或比例已变化，请转回原方向或替换基准");
      return;
    }
    setAfter(copyFrame(el));
  }
  return (
    <div className="ph ph-stack ad">
      {captureDraft && board && before && after && <ExperienceEditor
        project={project}
        projects={projects.filter((p) => p.id === project)}
        notes={captureDraft.notes}
        pictures={captureDraft.pictures}
        close={() => setCaptureDraft(undefined)}
        saved={() => {
          setCaptureDraft(undefined);
          notify("已收录到元工具中心 · 功能经验库");
        }}
      />}
      <div className="ph-row">
        <h1>安卓工作台</h1>
        <select
          aria-label="目标项目"
          value={project}
          disabled={!!shot}
          onChange={(e) => {
            setText("");
            setProject(e.target.value);
          }}
        >
          <option value="">临时调试</option>
          {projects.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>
        <select
          aria-label="调试设备"
          value={selected}
          disabled={!!shot || busy}
          onChange={(e) => {
            setReady(false);
            setText("");
            select(e.target.value);
            fail("");
          }}
        >
          <option value="">选择设备（{devices.length}）</option>
          {devices.map((d) => (
            <option key={key(d)} value={key(d)} disabled={!available(d)}>
              {d.model} · {d.serial}
              {available(d) ? "" : d.state === "unauthorized" ? " · 待授权" : " · 离线"}
            </option>
          ))}
        </select>
        <button onClick={() => reload((n) => n + 1)}>刷新</button>
      </div>
      {(error || failure) && <p role="alert">{error || failure}</p>}
      <div className="ad-body">
        <div className="ad-stage">
          {before && after && <AndroidCompare before={before} after={after} exit={() => setAfter(undefined)} />}
          <canvas
            inert={comparing}
            ref={canvas}
            aria-label="安卓画面"
            style={{
              display: !comparing && (shot || ready) ? "block" : "none",
              cursor: shot ? "crosshair" : "pointer",
            }}
            tabIndex={0}
            onKeyDown={(e) => {
              if (
                shot ||
                !ready ||
                !stream.current ||
                e.ctrlKey ||
                e.altKey ||
                e.metaKey ||
                e.nativeEvent.isComposing
              )
                return;
              if (e.key === "Enter") stream.current.key(66);
              else if (e.key === "Backspace") stream.current.key(67);
              else if (/^[ -~]$/.test(e.key)) stream.current.text(e.key);
              else return;
              e.preventDefault();
            }}
            onPaste={(e) => {
              if (shot || !ready || !stream.current) return;
              e.preventDefault();
              const value = e.clipboardData.getData("text");
              if (value.length > 200) return notify("一次最多粘贴 200 个字符");
              if (value) stream.current.paste(value);
            }}
            onWheel={(e) => {
              const el = e.currentTarget;
              if (!shot && ready && e.deltaY)
                stream.current?.scroll(
                  e.deltaY,
                  point(el.getBoundingClientRect(), el.width, el.height, e.clientX, e.clientY),
                  el,
                );
            }}
            onContextMenu={(e) => e.preventDefault()}
            onPointerDown={(e) => {
              if (region || !e.isPrimary || (e.button !== 0 && e.button !== 2) || (!shot && disabled)) return;
              const quick = e.button === 2 && !shot;
              if (e.button === 2) {
                e.preventDefault();
                if (quick) capture();
                else setTool("框选");
              } else if (shot && tool === "文字" && !label.trim()) {
                notify("先输入标注文字");
                return;
              }
              e.currentTarget.setPointerCapture(e.pointerId);
              drag.current = { start: position(e), time: performance.now(), id: e.pointerId, quick };
              if (!shot && !quick) stream.current?.touch("down", drag.current.start, e.currentTarget);
            }}
            onPointerMove={(e) => gesture(e, false)}
            onPointerUp={(e) => gesture(e, true)}
            onLostPointerCapture={(e) => {
              if (!shot && drag.current?.id === e.pointerId && !drag.current.quick) {
                stream.current?.touch("up", position(e), e.currentTarget);
                drag.current = undefined;
              }
            }}
            onPointerCancel={(e) => {
              if (!shot && drag.current && !drag.current.quick)
                stream.current?.touch("up", position(e), e.currentTarget);
              if (drag.current?.quick) freeze(undefined);
              else if (shot) paint(e.currentTarget, shot.base, shot.marks);
              drag.current = undefined;
            }}
          />
          {region && shot && (
            <form
              className="ad-pop"
              style={{ left: region.x, top: region.y }}
              onKeyDown={(e) => {
                if (e.key === "Escape") cancelRegion();
              }}
              onSubmit={(e) => {
                e.preventDefault();
                const value = String(new FormData(e.currentTarget).get("comment")).trim();
                if (!value) return;
                freeze({ ...shot, marks: [...shot.marks, { ...region.mark, text: value }] });
                setRegion(undefined);
              }}
            >
              <input
                autoFocus
                required
                maxLength={180}
                name="comment"
                aria-label="区域批注"
                placeholder="这个区域要怎么改？"
              />
              <div className="ph-row">
                <button className="primary">添加批注</button>
                <button type="button" onClick={cancelRegion}>
                  取消
                </button>
              </div>
            </form>
          )}
          {!comparing && !shot && !ready && (
            <div>
              <Phone20Regular />
              <h2>
                {device ? "正在读取画面…" : devices.some(available) ? "选择一台设备开始" : "等待设备连接"}
              </h2>
              <p>通过 USB 或无线 ADB 连接，在安卓设备上允许调试。</p>
            </div>
          )}
        </div>
        <aside inert={!!region} className="ph-box ph-stack">
          {before && after ? (
            <>
              <h2>改前改后对比</h2>
              <strong>左侧改前 · 右侧改后</strong>
              <small>拖动画面上的分割线。两张图已冻结，可放心拖动。</small>
              <small>
                {name} · {device?.model}
                <br />
                改前 {before.width} × {before.height}
                <br />
                改后 {after.width} × {after.height}
              </small>
              <button className="primary" onClick={() => setAfter(undefined)}>
                返回投屏
              </button>
              {project && (
                <button onClick={() => setCaptureDraft({
                  notes: [device?.model, before.width + " × " + before.height, baseline?.notes]
                    .filter(Boolean).join("\n"),
                  pictures: [before, after].map((frame) => frame.toDataURL("image/png").split(",")[1]),
                })}>
                  保存为可复用功能
                </button>
              )}
              <button
                onClick={() => {
                  setBaseline({ projectId: project, connection: selected, base: after, notes: "" });
                  setAfter(undefined);
                }}
              >
                用改后替换基准
              </button>
              <button onClick={clearBaseline}>清除基准</button>
            </>
          ) : !shot ? (
            <>
              <h2>{device?.model || "设备调试"}</h2>
              <small>
                {ready
                  ? fallback
                    ? "截图模式 · 左键操作，右键批注。" + fallback
                    : "scrcpy 实时 · 左键拖动，滚轮翻页，右键批注。"
                  : "选择设备后可点击、长按和滑动"}
              </small>
              <button className="primary" disabled={!ready} onClick={capture} title="Ctrl + Shift + S">
                <Camera20Regular /> 批注
              </button>
              {before ? (
                <>
                  <button className="primary" disabled={disabled} onClick={compare}>
                    对比当前
                  </button>
                  <div className="ph-row">
                    <button disabled={disabled} onClick={pin}>
                      替换基准
                    </button>
                    <button onClick={clearBaseline}>清除基准</button>
                  </div>
                </>
              ) : (
                <button disabled={disabled} onClick={pin}>
                  固定改前画面
                </button>
              )}
              <div className="ph-row">
                <button disabled={disabled} onClick={() => send({ kind: "back" })}>
                  返回
                </button>
                <button disabled={disabled} onClick={() => send({ kind: "home" })}>
                  桌面
                </button>
                <button disabled={disabled} onClick={() => send({ kind: "enter" })}>
                  回车
                </button>
                <button disabled={disabled} onClick={() => send({ kind: "delete" })}>
                  退格
                </button>
              </div>
              <form
                className="ph-row"
                onSubmit={(e) => {
                  e.preventDefault();
                  void send({ kind: "text", text });
                }}
              >
                <input
                  className="ph-grow"
                  aria-label="输入到设备"
                  maxLength={200}
                  value={text}
                  placeholder={fallback ? "英文或数字" : "中文或英文"}
                  onChange={(e) => setText(e.target.value)}
                />
                <button disabled={disabled || !text}>输入</button>
              </form>
              {ready && !fallback && (
                <small>点手机输入框后可直接打英文。中文用上方输入或 Ctrl+V，会写入设备剪贴板。</small>
              )}
              <strong>本次反馈 · {name}</strong>
              {!history.some((s) => s.projectId === project) && (
                <small>截图后画圈、写备注，再复制到项目会话。最近 6 张保留到退出。</small>
              )}
              {history
                .filter((s) => s.projectId === project)
                .map((s) => (
                  <button className="ad-record" key={s.id} onClick={() => freeze(s)}>
                    {s.note || s.source.model}
                    <small>{s.source.time}</small>
                  </button>
                ))}
            </>
          ) : (
            <>
              <div className="ph-row">
                <h2>截图标注</h2>
                <button onClick={resume}>完成并返回</button>
              </div>
              <small>{feedback(shot.source, "")}</small>
              {sameTarget(shot, project, selected) && (
                <button onClick={pin}>{before ? "用原图替换基准" : "用原图固定基准"}</button>
              )}
              <div className="ph-row">
                {(["框选", "圈选", "箭头", "文字"] as const).map((k) => (
                  <button key={k} aria-pressed={tool === k} onClick={() => setTool(k)}>
                    {k}
                  </button>
                ))}
                <button
                  disabled={!shot.marks.length}
                  onClick={() => freeze({ ...shot, marks: shot.marks.slice(0, -1) })}
                >
                  撤销
                </button>
              </div>
              {tool === "框选" && <small>点一下要改的地方，或拖出一个框。</small>}
              {shot.marks
                .filter((m) => m.kind === "框选")
                .map((m, i) => (
                  <small key={i}>
                    {i + 1} · {m.text}
                  </small>
                ))}
              {tool === "文字" && (
                <input
                  value={label}
                  onChange={(e) => setLabel(e.target.value)}
                  placeholder="输入文字后点击画面"
                />
              )}
              <input
                placeholder="应用版本（可选）"
                value={shot.source.version}
                onChange={(e) => freeze({ ...shot, source: { ...shot.source, version: e.target.value } })}
              />
              <textarea
                rows={3}
                placeholder="哪里有问题？希望怎么改？"
                value={shot.note}
                onChange={(e) => freeze({ ...shot, note: e.target.value })}
              />
              {shot.projectId ? (
                <AndroidSend
                  key={shot.id}
                  project={shot.projectId}
                  notify={notify}
                  description={feedback(shot.source, annotatedText(shot.note, shot.marks))}
                  image={() => canvas.current!.toDataURL().split(",")[1]}
                />
              ) : (
                <small>如需直发，请先选择项目再截图。</small>
              )}
              <button className="primary" onClick={() => output("图文")}>
                复制图文反馈
              </button>
              <div className="ph-row">
                <button onClick={() => output("文字")}>复制文字</button>
                <button onClick={() => output("保存")}>保存 PNG</button>
              </div>
            </>
          )}
        </aside>
      </div>
    </div>
  );
}
