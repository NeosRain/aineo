//! 集成测试用的入口程序。
use std::{env, process, thread, time::Duration};

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    println!("cwd={}", env::current_dir().unwrap().display());
    println!("args={args:?}");
    eprintln!("test stderr");
    let mut code = 0;
    for pair in args.windows(2) {
        match pair[0].as_str() {
            "--sleep" => thread::sleep(Duration::from_secs(pair[1].parse().unwrap())),
            "--exit" => code = pair[1].parse().unwrap(),
            _ => {}
        }
    }
    process::exit(code);
}
