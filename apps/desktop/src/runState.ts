import { invoke } from "@tauri-apps/api/core";

// 核心库查询状态和启停共用非阻塞文件锁，避免两个轮询与按钮操作相互抢锁。
let pending: Promise<unknown> = Promise.resolve();

export function runState<T>(command: "list" | "detail" | "launch" | "stop", id?: string) {
  const execute = () => invoke<T>(command, { id });
  // 前一个请求的错误由原调用方显示，后续请求仍可继续。
  const result = pending.then(execute, execute);
  pending = result;
  return result;
}
