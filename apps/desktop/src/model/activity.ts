const actions = new Map(Object.entries({
  apply_profile: "套用方案", undo_profile: "撤回方案",
  set_toggle: "切换开关", set_setting: "修改设置", run_action: "执行操作",
  launch: "启动", stop: "停止", write_config: "改配置原文", restore_backup: "还原备份",
  migrate_app: "迁移", restore_migration: "还原迁移", install: "安装", update: "更新",
  uninstall: "卸载", register: "登记", create_app: "创建软件", set_app_connection: "指定 API 连接",
  set_default_connection: "设置默认连接", set_category: "修改主分类", set_tags: "修改标签",
}));

// 早期 MCP 工具名带 _app 后缀。
for (const key of ["launch", "stop", "install", "update", "uninstall", "register"]) {
  actions.set(key + "_app", actions.get(key)!);
}

export function actionName(key: string) {
  return actions.get(key) ?? key;
}

export function dayLabel(seconds: number, now = new Date()) {
  const date = new Date(seconds * 1000);
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (date.toDateString() === now.toDateString()) return "今天";
  if (date.toDateString() === yesterday.toDateString()) return "昨天";
  return [date.getFullYear(), date.getMonth() + 1, date.getDate()]
    .map(n => String(n).padStart(2, "0")).join("-");
}
