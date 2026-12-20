import { invoke } from "@tauri-apps/api/core";

// 查询状态、启停和写配置时的重启判断共用非阻塞文件锁。
let pending: Promise<unknown> = Promise.resolve();

type Command = "list" | "detail" | "launch" | "stop" | "set_setting" |
  "write_config" | "restore_backup" | "set_toggle" | "takeover";

export function runState<T>(command: Command, id?: string, args?: Record<string, unknown>) {
  const execute = () => invoke<T>(command, { ...args, id });
  // 前一个请求的错误由原调用方显示，后续请求仍可继续。
  const result = pending.then(execute, execute);
  pending = result;
  return result;
}
