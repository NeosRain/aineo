import type { Resource } from "./projects";

export type Discovery = {
  resources: Resource[];
  warnings: string[];
  skills: { key: string; name: string; guide: string; source: string }[];
};

const rules: Record<string, RegExp> = {
  starter: /.*/,
  windows: /多端|跨端|适配|响应式|自适应|横竖屏|分屏/,
  android: /安卓|android|compose|apk/,
  tablet: /平板|双栏|分屏|tablet|ipad|多端/,
  fold: /折叠|铰链|foldable/,
  insets: /安卓|android|compose|沉浸式|软键盘|输入法/,
  desktop: /桌面|windows|winui|tauri|electron|多显示器/,
  web: /网页|响应式|前端|浏览器|\bweb\b|网站|vue|html|css|next\.js/,
  apple: /swift|iphone|ipad|ios\b|macos|苹果/,
  flutter: /flutter|dart\b/,
  expo: /react[ -]?native|\bexpo\b/,
  input: /触控|键鼠|焦点|多端|键盘|鼠标|无障碍/,
  access: /字[体号]|长文本|无障碍|读屏|多语言|a11y/,
  qa: /多端|跨端|适配|截图回归|分屏|折叠屏|平板|横竖屏/,
};

export function recommend(tools: Resource[], goal: string, selected: string[]) {
  const text = goal.toLowerCase();
  const android = rules.android.test(text);
  const used = new Set(selected);
  const device = tools.some((t) => t.kind === "device" && used.has(t.id))
    ? undefined
    : tools.find((t) => t.kind === "device" && /模拟器|avd|emulator/i.test(t.name));
  return tools
    .filter((t) => {
      if (used.has(t.id) || t.name.includes("专用")) return false;
      if (t.kind === "device") return android && t === device;
      if (t.target.startsWith("builtin:")) return rules[t.target.slice(8)]?.test(text);
      const name = t.name.toLowerCase();
      if (t.kind === "environment") {
        if (android && /android|安卓|^java$|jdk/.test(name)) return true;
        if (/rust|tauri/.test(text) && name === "rust cargo") return true;
        if (/node|vue|react|网页|前端|tauri/.test(text) && name === "node.js") return true;
      }
      if (t.kind === "skill" && android && /android|安卓|compose/.test(name)) return true;
      return name.split(/[ ·]+/).some((word) => word.length >= 2 && text.includes(word));
    })
    .map((t) => t.id);
}
