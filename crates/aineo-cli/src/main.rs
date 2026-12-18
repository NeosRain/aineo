//! aineo 命令行入口。

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("version" | "--version" | "-V") => println!("aineo {}", aineo_core::version()),
        _ => {
            println!(
                "aineo {} · AI 软件管理中枢（早期开发中）",
                aineo_core::version()
            );
            println!("用法：aineo version");
        }
    }
}
