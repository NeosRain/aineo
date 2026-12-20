import { expect, it } from "vitest";
import { apiOptions } from "./api";

it("跟随默认显示当前名称并只列出兼容的连接", () => {
  // 场景：默认是中转，清单限定类型时，仍提供跟随默认和不使用
  const connections = [
    { id: "relay", name: "中转", kind: "openai", is_default: true },
    { id: "other", name: "自建", kind: "other", is_default: false },
  ];
  expect(apiOptions(connections, ["openai"])).toEqual([
    { value: "default", label: "跟随默认（当前：中转）" },
    { value: "relay", label: "中转" },
    { value: "none", label: "不使用" },
  ]);
  expect(apiOptions([])[0].label).toBe("跟随默认（当前：未设置）");
});
