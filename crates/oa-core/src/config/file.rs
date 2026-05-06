//! 配置文件 I/O。
//!
//! 平台特定路径（~/.config/open-agent/config.toml 等），
//! 启动时加载配置，变更时保存。支持环境变量覆盖 API Key。

use std::fs;
use std::path::PathBuf;

use tracing::{debug, info};

use super::settings::AppConfig;

/// 获取配置文件路径（平台特定）
///
/// - Linux:   ~/.config/open-agent/config.toml
/// - macOS:   ~/Library/Application Support/open-agent/config.toml
/// - Windows: %APPDATA%/open-agent/config.toml
pub fn config_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("open-agent").join("config.toml")
}

/// 获取数据目录路径（对话存储等）
pub fn data_dir() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("open-agent")
}

/// 加载配置。
///
/// 优先级：环境变量 OPEN_AGENT_API_KEY > 配置文件 > 默认值
pub fn load_config() -> Result<AppConfig, ConfigFileError> {
    let path = config_path();

    if !path.exists() {
        info!("配置文件不存在，使用默认配置并创建：{}", path.display());
        let config = AppConfig::default();
        save_config(&config)?;
        return Ok(config);
    }

    debug!("从 {} 加载配置", path.display());
    let content = fs::read_to_string(&path).map_err(|e| ConfigFileError::Read {
        path: path.clone(),
        source: e,
    })?;

    let mut config: AppConfig = toml::from_str(&content).map_err(|e| ConfigFileError::Parse {
        path: path.clone(),
        source: e,
    })?;

    // 环境变量覆盖 + 旧格式迁移
    config.apply_env_overrides();
    config.normalize();

    Ok(config)
}

/// 保存配置到文件。
///
/// 自动创建父目录，设置文件权限为 600（仅所有者可读写）。
pub fn save_config(config: &AppConfig) -> Result<(), ConfigFileError> {
    let path = config_path();

    // 创建父目录
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| ConfigFileError::Write {
            path: path.clone(),
            source: e,
        })?;
    }

    let toml_str =
        toml::to_string_pretty(config).map_err(|e| ConfigFileError::Serialize { source: e })?;

    debug!("保存配置到 {}", path.display());
    fs::write(&path, &toml_str).map_err(|e| ConfigFileError::Write {
        path: path.clone(),
        source: e,
    })?;

    // 设置文件权限为 600（仅 Unix）
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = fs::metadata(&path) {
            let mut perms = metadata.permissions();
            perms.set_mode(0o600);
            let _ = fs::set_permissions(&path, perms);
        }
    }

    Ok(())
}

/// 配置文件操作错误
#[derive(Debug, thiserror::Error)]
pub enum ConfigFileError {
    /// 读取配置文件失败
    #[error("读取配置文件失败：{path} —— {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },

    /// 解析配置文件失败
    #[error("解析配置文件失败：{path} —— {source}")]
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },

    /// 序列化配置失败
    #[error("序列化配置失败：{source}")]
    Serialize { source: toml::ser::Error },

    /// 写入配置文件失败
    #[error("写入配置文件失败：{path} —— {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_data_dir_exists() {
        let dir = data_dir();
        // data_dir 应返回非空路径
        assert!(!dir.as_os_str().is_empty());
    }

    #[test]
    fn test_config_path_has_filename() {
        let path = config_path();
        assert_eq!(path.file_name().unwrap(), "config.toml");
    }
}
