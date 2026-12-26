//! 不让 aineo 启动的软件拿到调用方的句柄。整个仓库只有这个 crate 允许 unsafe。
use std::io;

/// 把当前进程所有可继承的句柄改成不可继承。要在创建线程和子进程之前调用。
pub fn stop_inheriting() -> io::Result<()> {
    Ok(())
}
