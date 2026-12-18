// 界面文字集中在这里；以后加英文只需补一份字典。
const zhCN = {
  "app.placeholder": "aineo · 界面开发中",
} as const;

export type MessageKey = keyof typeof zhCN;

export function t(key: MessageKey): string {
  return zhCN[key];
}
