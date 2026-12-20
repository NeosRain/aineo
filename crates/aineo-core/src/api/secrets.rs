//! 凭据与连接元数据分开，后端错误不能携带输入值。
use crate::home::Home;

pub trait Secrets {
    fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, key: &str) -> Result<(), String>;
    fn delete(&self, id: &str) -> Result<(), String>;
}

pub struct KeyringSecrets;

#[cfg(windows)]
fn entry(id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("aineo", &format!("connection:{id}"))
        .map_err(|_| format!("无法打开连接「{id}」的 Windows 凭据"))
}

#[cfg(windows)]
impl Secrets for KeyringSecrets {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        match entry(id)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(format!("读取连接「{id}」的 Windows 凭据失败")),
        }
    }
    fn set(&self, id: &str, key: &str) -> Result<(), String> {
        entry(id)?
            .set_password(key)
            .map_err(|_| format!("保存连接「{id}」的 Windows 凭据失败"))
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        match entry(id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(format!("删除连接「{id}」的 Windows 凭据失败")),
        }
    }
}

// 避免 keyring 在非 Windows 上退回不持久的模拟后端。
#[cfg(not(windows))]
impl Secrets for KeyringSecrets {
    fn get(&self, _: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn set(&self, _: &str, _: &str) -> Result<(), String> {
        Err("保存 API key 需要 Windows 凭据管理器".into())
    }
    fn delete(&self, _: &str) -> Result<(), String> {
        Err("删除 API key 需要 Windows 凭据管理器".into())
    }
}

pub fn secrets(_home: &Home) -> Box<dyn Secrets> {
    #[cfg(debug_assertions)]
    if let Some(file) = std::env::var_os("AINEO_SECRETS_FILE") {
        return Box::new(fake::FileSecrets(_home.clone(), file.into()));
    }
    Box::new(KeyringSecrets)
}

#[cfg(debug_assertions)]
mod fake {
    use super::*;
    use crate::{prefs::atomic_write, registry::checked_child};
    use std::{collections::BTreeMap, fs, path::PathBuf};

    // 仅供跨进程测试。限于测试根目录直属文件，失败也不回退到系统凭据。
    pub(super) struct FileSecrets(pub Home, pub PathBuf);
    type Values = BTreeMap<String, String>;
    impl FileSecrets {
        fn read(&self) -> Result<Values, String> {
            let path = &self.1;
            if path.parent() != Some(self.0.root.as_path()) {
                return Err("模拟凭据文件必须在测试根目录下".into());
            }
            if checked_child(path).map_err(|e| e.to_string())?.is_none() {
                return Ok(Values::new());
            }
            let data = fs::read(path)
                .map_err(|e| format!("无法读取模拟凭据文件「{}」：{e}", path.display()))?;
            serde_json::from_slice(&data)
                .map_err(|_| format!("模拟凭据文件「{}」格式错误", path.display()))
        }
        fn save(&self, values: Values) -> Result<(), String> {
            let text = serde_json::to_string(&values).map_err(|_| "生成模拟凭据失败")?;
            atomic_write(&self.1, &text).map_err(|e| e.to_string())
        }
    }
    impl Secrets for FileSecrets {
        fn get(&self, id: &str) -> Result<Option<String>, String> {
            Ok(self.read()?.remove(id))
        }
        fn set(&self, id: &str, key: &str) -> Result<(), String> {
            let mut values = self.read()?;
            values.insert(id.into(), key.into());
            self.save(values)
        }
        fn delete(&self, id: &str) -> Result<(), String> {
            let mut values = self.read()?;
            values.remove(id);
            self.save(values)
        }
    }
}
