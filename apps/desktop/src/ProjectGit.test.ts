import { test, expect } from "vitest";
import { matches, syncLabel, type GitRow } from "./model/projectGit";

test("本地改动和尚未推送的提交可以同时筛到", () => {
  // 场景：分支分叉且工作区有修改，两个筛选均能命中
  const status = {
    branch: "main",
    upstream: "origin/main",
    changed: 2,
    ahead: 1,
    behind: 3,
    files: [],
    detached: false,
    conflicts: 0,
    initial: false,
  };
  const row: GitRow = { id: "p1", name: "甲", error: null, status };
  expect(matches(row, "未提交")).toBe(true);
  expect(matches(row, "未推送")).toBe(true);
  expect(syncLabel(status)).toBe("未推送 1 · 落后 3");
  const local = { ...status, upstream: null, ahead: null, behind: null };
  expect(matches({ ...row, status: local }, "未推送")).toBe(false);
  expect(matches({ ...row, status: local }, "无上游")).toBe(true);
  expect(syncLabel(local)).toBe("未设置上游");
  expect(matches({ ...row, status: null, error: "不可用" }, "未提交")).toBe(false);
});
