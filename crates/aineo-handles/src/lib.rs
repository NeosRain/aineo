//! 不让 aineo 启动的软件拿到调用方的句柄，并提供全局快捷键占用探测。
//! 整个仓库只有这个 crate 允许 unsafe。
use std::io;
pub mod hotkey;
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{
        ERROR_INVALID_HANDLE, GetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT,
        SetHandleInformation,
    },
    System::Threading::{GetCurrentProcess, GetProcessHandleCount},
};

/// 把当前进程所有可继承的句柄改成不可继承。要在创建线程和子进程之前调用。
#[cfg(windows)]
pub fn stop_inheriting() -> io::Result<()> {
    let mut remaining = 0;
    // SAFETY: 当前进程的伪句柄无需关闭，remaining 是有效的输出参数。
    if unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut remaining) } == 0 {
        return Err(io::Error::last_os_error());
    }

    let mut first_error = None;
    // Windows 句柄值按 4 对齐，中间可能有空位。计数只是快照，另设探测上限。
    for value in (4usize..=0x4_0000).step_by(4) {
        if remaining == 0 {
            break;
        }
        let handle = value as HANDLE;
        let mut flags = 0;
        // SAFETY: 系统检查候选句柄是否有效，flags 在调用期间可写。
        if unsafe { GetHandleInformation(handle, &mut flags) } == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_INVALID_HANDLE as i32) {
                first_error.get_or_insert(error);
            }
            continue;
        }
        remaining -= 1;
        if flags & HANDLE_FLAG_INHERIT == 0 {
            continue;
        }
        // SAFETY: 刚查到当前进程的有效句柄，掩码只修改继承标记，不关闭句柄。
        if unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) } == 0 {
            first_error.get_or_insert_with(io::Error::last_os_error);
        }
    }
    first_error.map_or(Ok(()), Err)
}

/// 非 Windows 平台无需清理句柄。
#[cfg(not(windows))]
pub fn stop_inheriting() -> io::Result<()> {
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::{
        io::Read,
        os::windows::io::AsRawHandle,
        process::Command,
        time::{Duration, Instant},
    };

    #[test]
    fn 清理后子进程拿不到管道() {
        // 场景：把管道写端设为可继承，清理后启动子进程，子进程仍在运行时就读到结束（issue #015）
        let (mut reader, writer) = io::pipe().unwrap();
        // SAFETY: writer 在调用期间持有有效的管道写端，只设置可继承标记。
        let ok = unsafe {
            SetHandleInformation(
                writer.as_raw_handle(),
                HANDLE_FLAG_INHERIT,
                HANDLE_FLAG_INHERIT,
            )
        };
        assert_ne!(ok, 0, "{}", io::Error::last_os_error());
        stop_inheriting().unwrap();

        let mut child = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep 20",
            ])
            .spawn()
            .unwrap();
        drop(writer);
        let start = Instant::now();
        let result = reader.read(&mut [0]);
        let elapsed = start.elapsed();
        let running = child.try_wait().unwrap().is_none();
        if running {
            child.kill().unwrap();
        }
        child.wait().unwrap();
        assert_eq!(result.unwrap(), 0);
        assert!(
            elapsed < Duration::from_secs(8),
            "等待管道结束耗时 {elapsed:?}"
        );
        assert!(running);
    }
}
