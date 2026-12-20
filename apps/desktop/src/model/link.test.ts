import { expect, test } from "vitest";
import { decide } from "./link";
import type { Listing } from "./catalog";

const app = { id: "abc", name: "ABC", description: "", tags: [], category: null,
  repo: "owner/abc", manifest_sha256: "hash", status: "available" } as const;
const listing: Listing = { apps: [{ ...app, tags: [] }], errors: [], stale: false };
const install = { kind: "install", id: "abc" } as const;

test("未安装时只打开确认框", () => {
  // 场景：软件目录有这个软件且未安装，显示对应条目的确认框
  expect(decide(install, listing, [])).toEqual({ kind: "confirm", app });
});

test("软件目录里没有这个软件", () => {
  // 场景：安装链接的 ID 不在目录里，给出提示
  expect(decide(install, { ...listing, apps: [] }, [])).toEqual({ kind: "message", text: "软件目录里没有这个软件" });
});

test("已安装时提供打开选项", () => {
  // 场景：软件已装或可更新，均只提供打开选项
  for (const status of ["installed", "updatable"] as const) {
    expect(decide(install, { ...listing, apps: [{ ...listing.apps[0], status }] }, []))
      .toEqual({ kind: "installed", id: "abc" });
  }
});

test("打开链接只看本地登记", () => {
  // 场景：已登记跳详情，未登记提示未安装，无需访问软件目录
  const open = { kind: "open", id: "abc" } as const;
  expect(decide(open, undefined, ["abc"])).toEqual({ kind: "detail", id: "abc" });
  expect(decide(open, undefined, ["xyz"])).toEqual({ kind: "message", text: "未安装" });
});

test("坏链接提示无法识别", () => {
  // 场景：后端解析失败时显示提示
  expect(decide({ kind: "invalid" }, undefined, [])).toEqual({ kind: "message", text: "无法识别的链接" });
});
