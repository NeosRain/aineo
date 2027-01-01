import { useLayoutEffect, useState, useRef } from "react";
import { splitAt } from "./model/androidCompare";

export function AndroidCompare({
  before,
  after,
  exit,
}: {
  before: HTMLCanvasElement;
  after: HTMLCanvasElement;
  exit: () => void;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [percent, setPercent] = useState(50);
  const { width, height } = after;
  useLayoutEffect(() => {
    const el = canvas.current!;
    const ctx = el.getContext("2d")!;
    const x = Math.round((width * percent) / 100);
    ctx.drawImage(after, 0, 0);
    if (!x) return;
    ctx.save();
    ctx.beginPath();
    ctx.rect(0, 0, x, height);
    ctx.clip();
    ctx.drawImage(before, 0, 0, width, height);
    ctx.restore();
    if (x === width) return;
    const scale = Math.max(width, height) / 600;
    ctx.translate(x, height / 2);
    ctx.scale(scale, scale);
    ctx.fillStyle = "#007968";
    ctx.fillRect(-2, -300, 4, 600);
    ctx.fillStyle = "#ffffff";
    ctx.fillRect(-1, -300, 2, 600);
    ctx.beginPath();
    ctx.arc(0, 0, 15, 0, 2 * Math.PI);
    ctx.fill();
    ctx.fillStyle = "#007968";
    ctx.font = "bold 18px sans-serif";
    ctx.textAlign = "center";
    ctx.fillText("↔", 0, 6);
    ctx.resetTransform();
  }, [before, after, percent, width, height]);
  return (
    <canvas
      ref={canvas}
      width={width}
      height={height}
      tabIndex={0}
      role="slider"
      aria-label="改前改后分割线"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={percent}
      style={{ cursor: "ew-resize" }}
      onContextMenu={(e) => e.preventDefault()}
      onPointerDown={(e) => {
        if (!e.isPrimary || e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        setPercent(splitAt(e.clientX, e.currentTarget.getBoundingClientRect()));
      }}
      onPointerMove={(e) => {
        if (e.currentTarget.hasPointerCapture(e.pointerId))
          setPercent(splitAt(e.clientX, e.currentTarget.getBoundingClientRect()));
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") exit();
        else if (e.key === "Home") setPercent(0);
        else if (e.key === "End") setPercent(100);
        else if (e.key === "ArrowLeft") setPercent((v) => Math.max(0, v - 1));
        else if (e.key === "ArrowRight") setPercent((v) => Math.min(100, v + 1));
        else return;
        e.preventDefault();
      }}
    />
  );
}
