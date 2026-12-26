# 踩坑索引

一行一条：现象 → issue 编号 → 测试名。详情在 `issues/closed/`。
- 登记时 --entry 里的反斜杠被吞掉 → #010 → `registry::tests::入口保留反斜杠`
- 写设置不校验范围/可选值 → #011 → `settings::tests::写入超出范围被拒绝`
- 配置路径正反斜杠混用 → #012 → `settings::tests::配置路径统一反斜杠`
- INI 新增键时注释丢失 → #013 → `settings::tests::ini新增键保留注释`
- 共用解释器的软件被误认成在运行，停止会误杀别的软件 → #014 → `launch::tests::共用解释器时只停止自己的脚本`
