// 界面文字集中在这里；以后加英文只需补一份字典。
const zhCN = {
  migrate:"迁移到 aineo", migratedFrom:"迁移自", restoreMigration:"还原迁移",
  removeOld:"删除旧文件夹", removeQuestion:"迁移完成，删除旧文件夹？", retain:"保留旧文件夹",
  admin:"需要管理员权限，请在系统提示中确认。", noAdmin:"无需管理员权限。",
  migrating:"正在复制、校验并更新系统设置…", restoring:"正在还原软件和系统设置…",
  removing:"正在删除旧文件夹…", links:"快捷方式", tasks:"计划任务", components:"系统登记",
  migrationHint:"将复制整个文件夹。原文件夹会保留到你确认删除。", restoreMigrationHint:"将恢复原清单和系统设置，并移除 aineo 里的本体副本。",
  teardown:"卸载 aineo", keepAll:"保留软件和配置", restoreAll:"全部放回原处",
  keepAllHint:"保留软件、自启和配置。退出后可删除 aineo 程序，装回同一目录即可读取。",
  restoreAllHint:"逐个还原已迁移的软件，恢复快捷方式、自启和系统登记，并在桌面写入还原说明。",
  stopFirst:"请先关闭软件", noteAt:"还原说明已写入",
  uncategorized: "未分类",
  local: "本地",
  copy: "拷贝",
  "github-release": "GitHub",
  git: "Git",
  library:"我的软件", discover:"发现", agent:"Agent 动态", settings:"设置",
  root:"根目录", version:"版本", soon:"即将推出", count:"个", search:"搜索软件",
  card:"卡片", grid:"宫格", list:"列表", add:"添加软件", close:"关闭", cancel:"取消",
  folder:"文件夹", code:"源码", more:"更多", running:"运行中", stopped:"未运行", external:"（外部启动）",
  launch:"启动", stop:"停止", update:"更新", uninstall:"卸载", purge:"彻底卸载",
  source:"来源", location:"位置", entry:"入口", tags:"标签", logs:"运行日志",
  noLogs:"暂无运行日志", empty:"还没有软件，点击「添加软件」开始。", none:"没有找到匹配的软件",
  path:"文件夹路径", repo:"GitHub 仓库", localTab:"本地文件夹", id:"软件 ID（可选）",
  asset:"发布资产（可选）", auto:"留空自动识别", copyHint:"拷贝到 aineo 根目录",
  skip:"跳过校验（仅在信任来源时选择）", installed:"已添加软件", done:"成功",
  latest:"已是最新版本", keep:"将删除本体和日志，保留软件配置。",
  remove:"将删除整个软件文件夹，包括配置和日志。此操作无法撤销。",
  original:"将删除 aineo 内的登记文件夹及其全部内容。原文件夹不受影响。",
  confirm:"确认", loading:"正在加载…", required:"请填写文件夹路径或仓库。",
  repoHint:"owner/name", failure:"操作失败", localInfo:"原地登记", copyInfo:"拷贝登记",
  toggles:"开关", mixed:"部分开启", unset:"未设置", invalidNumber:"请输入有效数字。",
  configs:"配置文件", exists:"已存在", missing:"不存在", editRaw:"编辑原文", save:"保存",
  backups:"备份", noBackups:"暂无备份", bytes:"字节", restore:"还原",
  confirmRestore:"确认还原这份备份？", restoreHint:"还原前会自动备份现有配置文件。",
  restart:"重启", restartPrompt:"此项需要重启才生效，现在重启？", later:"稍后", now:"现在重启",
  actions:"操作", exitCode:"退出码", output:"查看输出", stdout:"标准输出", stderr:"错误输出",
  timedOut:"操作超时", backupKeep:"配置备份份数", backupRange:"请输入 1 到 100 的整数。",
  backupHint:"每个配置文件可保留 1–100 份备份，默认 10 份。", openRoot:"打开根目录",
  connection:"API 连接", tray:"托盘收纳", autostart:"开机自启",
  "app.placeholder": "aineo · 界面开发中",
} as const;

export type MessageKey = keyof typeof zhCN;

export function t(key: MessageKey): string {
  return zhCN[key];
}
