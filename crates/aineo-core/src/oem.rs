//! Windows 系统命令可能输出 UTF-8，也可能使用当前 OEM 代码页。
pub(crate) fn decode(bytes: &[u8]) -> String {
    decode_with(bytes, oemcp)
}

fn decode_with(bytes: &[u8], page: impl FnOnce() -> Option<u16>) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    match page().and_then(codepage::to_encoding) {
        Some(encoding) => encoding.decode(bytes).0.into_owned(),
        None => String::from_utf8_lossy(bytes).into_owned(),
    }
}

#[cfg(windows)]
fn oemcp() -> Option<u16> {
    winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Nls\CodePage")
        .ok()?
        .get_value::<String, _>("OEMCP")
        .ok()?
        .parse()
        .ok()
}
#[cfg(not(windows))]
fn oemcp() -> Option<u16> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    #[allow(non_snake_case)]
    fn 按OEM代码页解码() {
        // 场景：OEMCP 为 936，解码 GBK 错误，同时保留合法 UTF-8（issue #007）
        let gbk = [0xbe, 0xdc, 0xbe, 0xf8, 0xb7, 0xc3, 0xce, 0xca];
        assert_eq!(super::decode_with(&gbk, || Some(936)), "拒绝访问");
        assert_eq!(super::decode_with("中文".as_bytes(), || panic!()), "中文");
        assert_eq!(super::decode_with(&[0xff], || None), "�");
    }
}
