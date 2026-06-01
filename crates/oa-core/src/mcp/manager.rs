//! MCP 连接管理器 — 管理所有 MCP server 连接，路由工具调用。

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;
use tokio::sync::Mutex;
use tracing::{info, warn};

use super::client::McpClient;
use super::types::{McpConfig, McpPermission, McpToolDef};

/// MCP 工具全名的分隔符
pub const MCP_PREFIX: &str = "mcp__";

/// MCP 连接管理器
///
/// 管理所有 server 连接和工具路由。
/// 工具以 `mcp__{server}__{tool}` 格式暴露给 LLM。
pub struct McpManager {
    /// Server 名称 → 客户端（每个 client 内部已有 Mutex 保护 I/O）
    clients: HashMap<String, Arc<Mutex<McpClient>>>,
    /// Server 名称 → 权限级别
    permissions: HashMap<String, McpPermission>,
    /// 全名（mcp__server__tool）→ (server_name, tool_name)
    tool_index: HashMap<String, (String, String)>,
    /// 所有 MCP 工具定义（用于注入 LLM 上下文）
    tool_defs: Vec<(String, McpToolDef)>,
}

impl McpManager {
    /// 从配置文件加载并连接所有 MCP server
    pub async fn from_config(config: &McpConfig) -> Self {
        let mut clients: HashMap<String, Arc<Mutex<McpClient>>> = HashMap::new();
        let mut permissions = HashMap::new();
        let mut tool_index = HashMap::new();
        let mut tool_defs = Vec::new();

        for (name, server_config) in &config.mcp_servers {
            // 确定权限（默认 ask）
            let permission = server_config
                .permission
                .clone()
                .unwrap_or(McpPermission::Ask);

            if permission == McpPermission::Deny {
                info!("MCP server '{name}' 权限为 deny，跳过连接");
                permissions.insert(name.clone(), McpPermission::Deny);
                continue;
            }

            match McpClient::connect(name, server_config).await {
                Ok(client) => {
                    let tools = client.tools().to_vec();
                    for tool in &tools {
                        let full_name = mcp_tool_name(name, &tool.name);
                        tool_index.insert(
                            full_name.clone(),
                            (name.clone(), tool.name.clone()),
                        );
                        tool_defs.push((full_name, tool.clone()));
                    }
                    clients.insert(name.clone(), Arc::new(Mutex::new(client)));
                    permissions.insert(name.clone(), permission);
                    info!("MCP server '{name}' 已连接，{} 个工具", tools.len());
                }
                Err(e) => {
                    warn!("MCP server '{name}' 连接失败：{e}");
                }
            }
        }

        Self {
            clients,
            permissions,
            tool_index,
            tool_defs,
        }
    }

    /// 创建空的 manager（无 MCP server）
    pub fn empty() -> Self {
        Self {
            clients: HashMap::new(),
            permissions: HashMap::new(),
            tool_index: HashMap::new(),
            tool_defs: Vec::new(),
        }
    }

    /// 是否已连接任何 server
    pub fn is_empty(&self) -> bool {
        self.clients.is_empty()
    }

    /// 获取所有 MCP 工具定义（全名 + 定义），用于注入 LLM 上下文
    pub fn all_tool_defs(&self) -> &[(String, McpToolDef)] {
        &self.tool_defs
    }

    /// 执行 MCP 工具调用
    ///
    /// `full_name` 格式：`mcp__{server}__{tool}`
    pub async fn execute(&self, full_name: &str, args: Value) -> Result<String, String> {
        let (server, tool) = self.tool_index.get(full_name).ok_or_else(|| {
            format!("未找到 MCP 工具：{full_name}")
        })?;

        let client = self
            .clients
            .get(server)
            .ok_or_else(|| format!("MCP server '{server}' 未连接"))?;

        let mut guard = client.lock().await;
        guard.call_tool(tool, args).await
    }

    /// 检查工具的权限级别
    ///
    /// 返回 None 表示该工具不在 MCP 管理中（不是 MCP 工具）
    pub fn check_permission(&self, full_name: &str) -> Option<McpPermission> {
        let (server, _) = self.tool_index.get(full_name)?;
        self.permissions
            .get(server)
            .cloned()
            .or(Some(McpPermission::Ask))
    }
}

/// 构建 MCP 工具全名：`mcp__{server}__{tool}`
pub fn mcp_tool_name(server: &str, tool: &str) -> String {
    format!("{MCP_PREFIX}{server}__{tool}")
}

/// 从文件系统加载 MCP 配置（用户级 + 项目级，项目级覆盖）
pub fn load_mcp_config(workspace: Option<&Path>) -> McpConfig {
    let mut config = McpConfig::default();

    // 用户级配置（~/.open-agent/mcp.json）
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        let user_path = Path::new(&home).join(".open-agent").join("mcp.json");
        if let Some(c) = read_config_file(&user_path) {
            config.mcp_servers.extend(c.mcp_servers);
        }
    }

    // 项目级配置（.mcp.json），覆盖用户级同名 server
    if let Some(ws) = workspace {
        let proj_path = ws.join(".mcp.json");
        if let Some(c) = read_config_file(&proj_path) {
            config.mcp_servers.extend(c.mcp_servers);
        }
    }

    config
}

fn read_config_file(path: &Path) -> Option<McpConfig> {
    match std::fs::read_to_string(path) {
        Ok(content) => match serde_json::from_str::<McpConfig>(&content) {
            Ok(config) => Some(config),
            Err(e) => {
                warn!("解析 MCP 配置文件失败 {}：{e}", path.display());
                None
            }
        },
        Err(_) => None,
    }
}
