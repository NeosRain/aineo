type Size = { width: number; height: number };
export function aligned(before: Size, after: Size) {
  // 允许编码器将缩放后的尺寸对齐到块边界。
  return (
    before.width > before.height === after.width > after.height &&
    Math.abs((before.width * after.height) / (before.height * after.width) - 1) < 0.01
  );
}

export function sameTarget(
  frame: { projectId: string; connection: string },
  project: string,
  connection: string,
) {
  return !!connection && frame.projectId === project && frame.connection === connection;
}

export function splitAt(x: number, rect: { left: number; width: number }) {
  return Math.max(0, Math.min(100, Math.round(((x - rect.left) * 100) / rect.width)));
}

export function copyFrame(source: HTMLCanvasElement) {
  const frame = document.createElement("canvas");
  frame.width = source.width;
  frame.height = source.height;
  frame.getContext("2d")!.drawImage(source, 0, 0);
  return frame;
}
