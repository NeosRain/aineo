//! 试注册全局快捷键，探测按键组合是否已被系统或其他程序占用。
use std::io;
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};

#[cfg(windows)]
const HOTKEY_ID: i32 = 0x4149;

/// 逐个试注册给定组合（Win32 修饰值和虚拟键码），立即释放，返回其中已被占用的项。
///
/// 同一进程里一次只扫一遍；别的 aineo 进程可能正好在试同一个组合，所以命中的再试一次。
///
/// 只有系统返回 1409（已注册）算占用，其他错误原样作为错误返回。
#[cfg(windows)]
pub fn occupied(combos: &[(u32, u8)]) -> io::Result<Vec<(u32, u8)>> {
    static SCANNING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _scanning = SCANNING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let found = scan(combos)?;
    if found.is_empty() {
        return Ok(found);
    }
    std::thread::sleep(std::time::Duration::from_millis(5));
    scan(&found)
}

#[cfg(windows)]
fn scan(combos: &[(u32, u8)]) -> io::Result<Vec<(u32, u8)>> {
    let mut found = Vec::new();
    for &(modifiers, vk) in combos {
        // SAFETY: 使用空窗口句柄和本模块专属的热键编号，注册成功后立即在下面释放。
        let registered =
            unsafe { RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, modifiers, u32::from(vk)) };
        if registered == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(1409) {
                found.push((modifiers, vk));
                continue;
            }
            return Err(io::Error::new(
                error.kind(),
                format!("试注册快捷键（修饰值 {modifiers:#06x}，键码 {vk:#04x}）失败：{error}"),
            ));
        }
        // SAFETY: 刚由本线程用同一编号注册成功，立即释放。
        let unregistered = unsafe { UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID) };
        if unregistered == 0 {
            let error = io::Error::last_os_error();
            return Err(io::Error::new(
                error.kind(),
                format!(
                    "释放试注册的快捷键（修饰值 {modifiers:#06x}，键码 {vk:#04x}）失败：{error}"
                ),
            ));
        }
    }
    Ok(found)
}

/// 非 Windows 平台不探测快捷键占用，总是返回空。
#[cfg(not(windows))]
pub fn occupied(_combos: &[(u32, u8)]) -> io::Result<Vec<(u32, u8)>> {
    Ok(Vec::new())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};

    const TEST_ID: i32 = 0x414A;

    #[test]
    fn 探测已注册的组合() {
        // 场景：测试进程自己注册 Ctrl+Alt+Shift+F24 后探测结果为已占用，释放后为空闲
        let modifiers = 0x0001 | 0x0002 | 0x0004;
        let vk = 0x87;
        // SAFETY: 使用空窗口句柄和独立编号注册测试用组合，结束后释放。
        let registered =
            unsafe { RegisterHotKey(std::ptr::null_mut(), TEST_ID, modifiers, u32::from(vk)) };
        assert_ne!(
            registered,
            0,
            "注册测试快捷键失败：{}",
            io::Error::last_os_error()
        );
        let before = occupied(&[(modifiers, vk)]).unwrap();
        // SAFETY: 释放上面刚注册的测试用组合。
        let released = unsafe { UnregisterHotKey(std::ptr::null_mut(), TEST_ID) };
        assert_ne!(
            released,
            0,
            "释放测试快捷键失败：{}",
            io::Error::last_os_error()
        );
        let after = occupied(&[(modifiers, vk)]).unwrap();
        assert_eq!(before, vec![(modifiers, vk)]);
        assert!(after.is_empty());
    }

    #[test]
    fn 同时探测互不误判() {
        // 场景：几个线程同时反复探测同一个空闲组合，谁都不把对方的试注册当成占用
        let free = [(0x0001 | 0x0002 | 0x0004, 0x86)];
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..500 {
                        assert!(occupied(&free).unwrap().is_empty());
                    }
                });
            }
        });
    }
}
