//! MCP 客户端 — 通过 stdio transport 与单个 MCP server 通信。
//!
//! 生命周期：connect() 启动子进程并完成初始化握手，
//! call_tool() 发送 tools/call，drop 时 kill 子进程。

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, BufWriter};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tracing::{info, warn};

use super::types::{JsonRpcRequest, JsonRpcResponse, McpServerConfig, McpToolDef};

/// MCP 客户端 — 管理与单个 MCP server 的 stdio 连接
pub struct McpClient {
    /// Server 名称（来自配置文件 key）
    name: String,
    /// 从此 server 发现的工具
    tools: Vec<McpToolDef>,
    /// 子进程句柄（保持存活使 kill_on_drop 生效）
    #[allow(dead_code)]
    process: Child,
    /// stdin writer（newline-delimited JSON）
    stdin: BufWriter<ChildStdin>,
    /// stdout reader（newline-delimited JSON）
    stdout_lines: tokio::io::Lines<BufReader<ChildStdout>>,
    /// JSON-RPC 请求 ID 计数器
    next_id: AtomicU64,
    /// I/O 超时（秒），防止 server 挂死
    timeout: Duration,
}

impl McpClient {
    /// 启动 server 进程并完成 MCP 初始化握手
    pub async fn connect(name: &str, config: &McpServerConfig) -> Result<Self, String> {
        let command = config
            .command
            .as_deref()
            .ok_or_else(|| format!("MCP server '{name}' 缺少 command 字段"))?;

        let mut cmd = Command::new(command);
        cmd.args(&config.args);
        for (k, v) in &config.env {
            cmd.env(k, v);
        }
        cmd.stdin(std::process::Stdio::piped());
        cmd.stdout(std::process::Stdio::piped());
        cmd.stderr(std::process::Stdio::inherit());
        cmd.kill_on_drop(true);

        let mut process = cmd
            .spawn()
            .map_err(|e| format!("启动 MCP server '{name}' 失败：{e}"))?;

        let stdin = process
            .stdin
            .take()
            .ok_or_else(|| format!("无法获取 '{name}' 的 stdin"))?;
        let stdout = process
            .stdout
            .take()
            .ok_or_else(|| format!("无法获取 '{name}' 的 stdout"))?;

        let mut client = Self {
            name: name.to_string(),
            tools: Vec::new(),
            process,
            stdin: BufWriter::new(stdin),
            stdout_lines: BufReader::new(stdout).lines(),
            next_id: AtomicU64::new(1),
            timeout: Duration::from_secs(60),
        };

        // ── 握手协议 ──
        // 1. initialize
        let init_params = serde_json::json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {
                "name": "open-agent",
                "version": env!("CARGO_PKG_VERSION")
            }
        });
        let _response = client
            .send_request("initialize", Some(init_params))
            .await
            .map_err(|e| format!("MCP server '{name}' initialize 失败：{e}"))?;

        // 2. initialized 通知
        client
            .send_notification("notifications/initialized", None)
            .await
            .map_err(|e| format!("MCP server '{name}' initialized 通知失败：{e}"))?;

        // 3. tools/list
        let tools_response = client
            .send_request("tools/list", None)
            .await
            .map_err(|e| format!("MCP server '{name}' tools/list 失败：{e}"))?;

        client.tools = parse_tools_list(&tools_response)?;
        info!(
            "MCP server '{}' 连接成功，{} 个工具",
            name,
            client.tools.len()
        );

        Ok(client)
    }

    /// 调用工具并返回结果文本
    pub async fn call_tool(&mut self, tool_name: &str, args: Value) -> Result<String, String> {
        let params = serde_json::json!({
            "name": tool_name,
            "arguments": args
        });
        let response = self
            .send_request("tools/call", Some(params))
            .await
            .map_err(|e| format!("tools/call '{tool_name}' 失败：{e}"))?;

        if let Some(err) = response.error {
            return Err(format!(
                "MCP 工具 '{}' 返回错误 ({}): {}",
                tool_name, err.code, err.message
            ));
        }

        let result = response.result.unwrap_or(Value::Null);
        // 提取 content 字段（MCP 规范：content 是数组，每项有 type 和 text）
        if let Some(content) = result.get("content") {
            if let Some(arr) = content.as_array() {
                let texts: Vec<String> = arr
                    .iter()
                    .filter_map(|item| {
                        item.get("type")
                            .and_then(|t| t.as_str())
                            .filter(|&t| t == "text")
                            .and_then(|_| item.get("text"))
                            .and_then(|t| t.as_str())
                            .map(String::from)
                    })
                    .collect();
                if !texts.is_empty() {
                    return Ok(texts.join("\n"));
                }
            }
        }
        // 回退：返回整个 result 的 JSON 字符串
        Ok(result.to_string())
    }

    /// 获取工具定义列表
    pub fn tools(&self) -> &[McpToolDef] {
        &self.tools
    }

    /// Server 名称
    pub fn name(&self) -> &str {
        &self.name
    }

    // ── 内部方法 ──

    /// 写入一行 newline-delimited JSON 到 stdin
    async fn write_line(&mut self, json: &str) -> Result<(), String> {
        self.stdin
            .write_all(json.as_bytes())
            .await
            .map_err(|e| format!("写入 stdin 失败：{e}"))?;
        self.stdin
            .write_all(b"\n")
            .await
            .map_err(|e| format!("写入 stdin 换行失败：{e}"))?;
        self.stdin
            .flush()
            .await
            .map_err(|e| format!("flush stdin 失败：{e}"))?;
        Ok(())
    }

    /// 发送 JSON-RPC 请求并等待匹配 id 的响应
    async fn send_request(
        &mut self,
        method: &str,
        params: Option<Value>,
    ) -> Result<JsonRpcResponse, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let request = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id,
            method: method.into(),
            params,
        };
        let json = serde_json::to_string(&request).map_err(|e| format!("JSON 序列化失败：{e}"))?;
        self.write_line(&json).await?;

        // 读取响应，带超时保护（防止 server 挂死）
        let read_future = async {
            let mut attempts = 0u32;
            loop {
                attempts += 1;
                if attempts > 100 {
                    return Err(format!(
                        "MCP server '{}' 在 100 行内未返回匹配的响应",
                        self.name
                    ));
                }
                let line = self
                    .stdout_lines
                    .next_line()
                    .await
                    .map_err(|e| format!("读取 stdout 失败：{e}"))?
                    .ok_or_else(|| {
                        format!("MCP server '{}' stdout 已关闭（进程可能已退出）", self.name)
                    })?;

                let line = line.trim();
                if line.is_empty() {
                    continue;
                }

                match serde_json::from_str::<JsonRpcResponse>(line) {
                    Ok(response) if response.id == id => return Ok(response),
                    Ok(_other) => continue,
                    Err(_) => {
                        warn!(
                            "MCP server '{}' 输出非 JSON：{}",
                            self.name,
                            &line[..line.len().min(120)]
                        );
                        continue;
                    }
                }
            }
        };

        tokio::time::timeout(self.timeout, read_future)
            .await
            .map_err(|_| {
                format!(
                    "MCP server '{}' 响应超时（{}s）",
                    self.name,
                    self.timeout.as_secs()
                )
            })?
    }

    /// 发送 JSON-RPC 通知（无需响应）
    async fn send_notification(
        &mut self,
        method: &str,
        params: Option<Value>,
    ) -> Result<(), String> {
        let notification = serde_json::json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        });
        let json =
            serde_json::to_string(&notification).map_err(|e| format!("JSON 序列化失败：{e}"))?;
        self.write_line(&json).await
    }
}

/// 解析 tools/list 响应
fn parse_tools_list(response: &JsonRpcResponse) -> Result<Vec<McpToolDef>, String> {
    let result = response
        .result
        .as_ref()
        .ok_or_else(|| "tools/list 响应无 result 字段".to_string())?;
    let tools = result
        .get("tools")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "tools/list 响应中缺少 tools 数组".to_string())?;

    let mut parsed = Vec::new();
    for tool in tools {
        match serde_json::from_value::<McpToolDef>(tool.clone()) {
            Ok(td) => parsed.push(td),
            Err(e) => {
                warn!("解析 MCP 工具定义失败：{e}");
            }
        }
    }
    Ok(parsed)
}

impl Drop for McpClient {
    fn drop(&mut self) {
        // kill_on_drop(true) 已在 spawn 时设置，这里仅记录
        info!("MCP server '{}' 连接已关闭", self.name);
    }
}
