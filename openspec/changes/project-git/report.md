# 项目 Git 总览

## 红

- cargo test -q -p neoflow-core --test project_hub 项目总览 退出 1，缺少 git_status 和 git_overview。
- Vitest ProjectGit 缺少 ./model/projectGit。

## 绿

- project_hub 16 项通过，前端 25 个文件 114 项通过。
- 临时仓库无窗口交互验收输出 PASS 5 projects, 1 dirty, 2 ahead, rename, untracked, details, refresh。
- neoflow dev gate 退出 0，GATE PASSED，回执 work/gates/20270102T094742-ai-project-git/receipt.json。
- 本地 release 桌面和 CLI 构建成功。独立试用目录登记四个项目，CLI 均读取成功。同步依据为本地跟踪记录。
