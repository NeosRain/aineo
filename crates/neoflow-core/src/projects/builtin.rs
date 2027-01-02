use serde::Serialize;

#[derive(Serialize)]
pub struct Skill {
    pub key: &'static str,
    pub name: &'static str,
    pub guide: &'static str,
    pub source: &'static str,
}

pub fn find(target: &str) -> Option<&'static Skill> {
    let key = target.strip_prefix("builtin:")?;
    SKILLS.iter().find(|s| s.key == key)
}

pub const SKILLS: &[Skill] = &[
    Skill {
        key: "starter",
        name: "项目开工 · 复用与验收",
        guide: "先核对项目目标和当前步骤，调用 search_experience 或 neoflow project experience search 按效果检索，核对来源、版本、排除条件和实际验证。列出可复用的 Skill、组件、工具链与共享设备。使用已登记环境，先查队列再连接已有模拟器。按最小可交付范围实现，记录验证命令、结果、阻塞和下一步。复用后调用 record_reuse，新的经验用 save_experience 提交草稿，区分已用与推测。交接前归还设备。",
        source: "https://github.com/android/skills/blob/main/testing/testing-setup/SKILL.md",
    },
    Skill {
        key: "windows",
        name: "多端适配 · 窗口与断点",
        guide: "先列出核心任务与主操作。记录可用内容宽度，找出标题、导航、表单开始互相遮挡的临界点。在临界点前后各缩放一步，按空间把侧栏切换为抽屉或底栏。连续拖动窗口，核对当前页、滚动位置和未提交表单。",
        source: "https://github.com/android/skills/blob/main/jetpack-compose/adaptive/SKILL.md",
    },
    Skill {
        key: "android",
        name: "Android · 手机与横屏",
        guide: "从现有 Android 工程识别 Compose 或 View 布局，先复现窄屏与横屏溢出。依据当前窗口约束分配主区和操作区，短屏允许内容滚动，主按钮必须可达。旋转两次，核对页面栈、草稿、列表位置及返回行为。",
        source: "https://github.com/android/skills/blob/main/jetpack-compose/adaptive/SKILL.md",
    },
    Skill {
        key: "tablet",
        name: "平板 · 双栏与分屏",
        guide: "选择一条列表记录并输入草稿。宽屏展示列表与详情双栏，给详情设可读宽度。切到半屏时退回单栏并保留选中项。再次展开，确保草稿仍在、返回只退一层，空列表有明确入口。",
        source: "https://github.com/android/skills/blob/main/jetpack-compose/adaptive/SKILL.md",
    },
    Skill {
        key: "fold",
        name: "折叠屏 · 铰链与状态",
        guide: "读取应用窗口与折叠特征，记录遮挡区域与方向。将操作按钮、输入框和视频控制避开铰链。无分隔特征时按普通窗口布局。执行折叠、展开、桌面姿态切换，核对焦点与播放位置，避免重复请求。",
        source: "https://github.com/android/skills/blob/main/jetpack-compose/adaptive/SKILL.md",
    },
    Skill {
        key: "insets",
        name: "Android · 安全区与软键盘",
        guide: "在手势和按键导航下分别打开首尾输入框，记录系统栏、刘海与键盘遮挡。明确每条边由哪一层消费 Insets，消除重复留白。切换横屏、弹出和收起输入法，验证光标与提交按钮始终可滚动到可见区。",
        source: "https://github.com/android/skills/blob/main/system/edge-to-edge/SKILL.md",
    },
    Skill {
        key: "desktop",
        name: "桌面 · 缩放与多显示器",
        guide: "在隔离环境记录初始窗口尺寸与缩放。分别验证 100%、150%、200% 显示比例，检查标题栏、弹窗定位、命中区与图标清晰度。模拟跨屏尺寸变化和断开副屏，恢复窗口时将可拖动区域限制在可用工作区。",
        source: "https://github.com/microsoft/winappCli/blob/main/plugins/winui/agent-plugin/skills/winui-code-review/SKILL.md",
    },
    Skill {
        key: "web",
        name: "Web · 响应式布局",
        guide: "从 320、768、1280 CSS 像素开始，记录横向溢出的元素与父容器。优先修复固定宽度、长文本与网格最小宽度。检查浏览器缩放、窄容器嵌套与横屏短视口。验证菜单可展开，表格可访问，正文无整页横向滚动。",
        source: "https://github.com/vercel-labs/agent-skills/blob/main/skills/web-design-guidelines/SKILL.md",
    },
    Skill {
        key: "apple",
        name: "SwiftUI · iPhone、iPad 与 Mac",
        guide: "识别现有导航结构。用紧凑与常规宽度预览列表和详情，在 iPad 分屏中切换栏数，保留选中项和导航路径。核对安全区、动态字体、弹窗锚点与 Mac 键盘焦点，输出各尺寸下任务完成路径。",
        source: "https://github.com/github/awesome-copilot/blob/main/skills/swiftui/SKILL.md",
    },
    Skill {
        key: "flutter",
        name: "Flutter · 自适应组件",
        guide: "用 LayoutBuilder 观察组件约束，用 MediaQuery 核对安全区和文字缩放。将页面状态提升至分支外，按可用宽度切换导航和网格列数。用宽窄两组 widget 测试切换尺寸，检查溢出异常和选中状态。",
        source: "https://github.com/flutter/agent-plugins/blob/main/skills/flutter-build-responsive-layout/SKILL.md",
    },
    Skill {
        key: "expo",
        name: "React Native · 手机与平板",
        guide: "以当前窗口宽度和字体比例驱动布局，复用工程已有的安全区方案。让列表随可用宽度调整列数，保留滚动锚点。分别验证 iOS 和 Android 键盘弹起、屏幕旋转、返回手势及底部按钮，记录平台差异。",
        source: "https://github.com/expo/skills/blob/main/plugins/expo/skills/expo-native-ui/SKILL.md",
    },
    Skill {
        key: "input",
        name: "多端输入 · 触控、键鼠与焦点",
        guide: "逐个列出依赖悬停、右键、拖动或长按的操作，为触屏和纯键盘提供等价入口。验证 Tab 顺序、可见焦点、Esc 关闭和焦点归还。模拟拖动中断或指针离开窗口，检查手势释放，防止重复触发。",
        source: "https://github.com/microsoft/a11y-llm-eval/blob/main/config/skills/building-accessible-ui/SKILL.md",
    },
    Skill {
        key: "access",
        name: "无障碍 · 大字体与长文本",
        guide: "用长标题、中文、英文和 200% 文字缩放检查主流程。为按钮提供可读名称，重要信息不能只靠颜色区分。核对换行、触控范围、读屏顺序和错误提示。逐项标明复现条件和通过依据。",
        source: "https://github.com/microsoft/a11y-llm-eval/blob/main/config/skills/building-accessible-ui/SKILL.md",
    },
    Skill {
        key: "qa",
        name: "多端验收 · 截图回归",
        guide: "从项目支持的平台中选择窄屏、宽屏和临界宽度。优先复用已有预览和获准的模拟设备，按项目队列借用并归还。固定同一数据、主题和滚动位置，分别截取改前改后。记录窗口尺寸、遮挡、点击结果与状态保留情况，未覆盖的组合单列。",
        source: "https://github.com/android/skills/blob/main/testing/testing-setup/SKILL.md",
    },
];
