# Skills 系统设计

参考 Claude Code 的 skills 系统，为 Open-Agent 实现可热更新的工作流封装能力。

---

## 背景

### Skills vs Tools

| | Tool（工具） | Skill（技能） |
|------|-------------|-------------|
| 定义方式 | Rust 代码，编译进二进制 | YAML frontmatter + Markdown，纯文本文件 |
| 能力 | 执行单一原子操作（读文件、搜索、执行命令） | 编排多个工具 + 指导行为 |
| 热更新 | 需重新编译 | 修改即生效 |
| 谁定义 | 开发者 | 用户 / 项目 / 插件 |
| 调用方式 | LLM 看到 function schema 自动调用 | 用户 `/name` 触发，或 LLM 根据描述主动调用 |

### 为什么需要

1. **用户可定制工作流** — 不用写代码就能教模型新技能
2. **项目级标准化** — 团队共享 `.open-agent/skills/review.md`，所有人用同一套代码审查流程
3. **减少重复 prompt** — 不用每次都打一大段「帮我写 commit message，格式是...」
4. **子 Agent 友好** — 子 Agent 可以调用 skill，减少 token 浪费

---

## Claude Code 的 Skills 系统（参考）

### 文件格式

```markdown
---
name: commit
description: 生成规范的 git commit message 并提交
allowed-tools: bash, read_file
---

## 步骤
1. 运行 `git diff --staged` 查看暂存区改动
2. 如果暂存区为空，运行 `git diff` 并提示用户 stage 文件
3. 按 conventional commits 格式生成 message（feat/fix/perf/refactor/docs）
4. 中文写 body，列出具体改动
5. 执行 `git commit -m "..."`，末尾加 Co-Authored-By 行
```

- **YAML frontmatter** — 元数据（name, description, allowed-tools 等）
- **Markdown body** — 注入给模型的 prompt 内容

### 加载来源（优先级从高到低）

| 来源 | 路径 | 作用域 |
|------|------|--------|
| 用户级 | `~/.open-agent/skills/` | 所有项目可用 |
| 项目级 | `.open-agent/skills/` | 仅当前项目 |
| 插件级 | 插件包内的 `skills/` | 随插件启用 |
| 内置 | 编译进二进制 | 系统自带 |

### 调用方式

1. **显式调用** — 用户输入 `/commit`，模型立即执行该 skill
2. **隐式调用** — 用户说「帮我提交代码」，模型看到 skill 列表中有 `commit`，其 description 匹配意图，主动调用
3. **链式调用** — skill A 的 prompt 里写「完成后调用 skill B」

### 调用流程

```
用户输入 → LLM 看到 skill 列表（name + description）
         → LLM 决定调用某个 skill
         → 引擎识别到 skill 调用
         → 将该 skill 的 Markdown body 注入为 system prompt
         → 模型开始执行（可以调 tool）
         → 执行完毕，skill 的 prompt 退出上下文
```

---

## Open-Agent 实现方案

### Skill 文件格式

与 Claude Code 一致：YAML frontmatter + Markdown。

```markdown
---
name: review
description: 审查当前分支的改动，输出结构化审查报告
allowed-tools: bash, read_file, grep, glob, task_create
model: sonnet
---

你是一个代码审查专家。审查当前分支相对于 main 的所有改动。

1. 运行 `git diff main...HEAD --stat` 查看改动文件列表
2. 逐个审查改动，重点关注：
   - 逻辑错误
   - 安全漏洞（SQL 注入、XSS、路径遍历）
   - 未处理的边界情况
   - 可复用但重复实现的代码
3. 输出结构化的审查报告
```

Frontmatter 字段：

| 字段 | 必填 | 说明 |
|------|------|------|
| `name` | ✅ | 唯一标识，kebab-case，如 `code-review` |
| `description` | ✅ | 一句话描述，LLM 根据这个匹配意图 |
| `allowed-tools` | ❌ | 逗号分隔的工具白名单，不填 = 全部可用 |
| `model` | ❌ | 覆盖模型，如 `sonnet` / `haiku` |
| `hidden` | ❌ | true 则不显示在 `/help` 列表中，只能隐式触发 |

### 新增大文件

#### 1. `crates/oa-core/src/skills/mod.rs`

Skills 系统的核心模块：加载、解析、注入。

```rust
use std::path::Path;
use serde::{Deserialize, Serialize};

/// Skill 定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillDefinition {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub allowed_tools: Option<Vec<String>>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub hidden: bool,
    /// 文件来源路径（用于日志和调试）
    #[serde(skip)]
    pub source_path: Option<std::path::PathBuf>,
    /// Markdown body（prompt 内容）
    #[serde(skip)]
    pub body: String,
}

/// Skills 注册表 — 管理所有已加载的 skill
pub struct SkillRegistry {
    skills: Vec<SkillDefinition>,
}

impl SkillRegistry {
    /// 从目录加载所有 .md 文件
    pub fn load_from_dir(path: &Path) -> Vec<SkillDefinition> { ... }

    /// 按名称查找
    pub fn find(&self, name: &str) -> Option<&SkillDefinition> { ... }

    /// 生成注入到 system prompt 的 skill 列表文本
    /// 格式：- `name`: description
    pub fn list_for_prompt(&self) -> String { ... }
}
```

#### 2. `crates/oa-core/src/skills/parser.rs`

解析 YAML frontmatter + Markdown body 的 markdown 文件：

```rust
/// 解析 skill 文件（YAML frontmatter + Markdown body）
/// 文件格式：
/// ---
/// name: my-skill
/// description: 一句话描述
/// ---
/// prompt body content...
pub fn parse_skill_file(content: &str) -> Result<SkillDefinition, String> {
    // 1. 检测以 "---" 开头的 frontmatter 块
    // 2. 用 serde_yaml 解析 YAML
    // 3. 剩余部分作为 Markdown body
}
```

### 修改文件

#### 3. `crates/oa-core/Cargo.toml`

新增依赖：

```toml
serde_yaml = "0.9"
```

#### 4. `crates/oa-tauri/src/state.rs` — `AppState` 新增字段

```rust
pub skill_registry: Arc<RwLock<SkillRegistry>>,
```

#### 5. `crates/oa-tauri/src/commands/chat.rs` — `build_system_prompt` 注入 skill 列表

```rust
// 注入 Skills 列表（放在 tools 说明部分之前）
let skills = state.skill_registry.read();
let skill_list = skills.list_for_prompt();
if !skill_list.is_empty() {
    prompt.push_str(&format!("\n\n## 可用技能 (Skills)\n\n{skill_list}\n\
        \n使用方式：用户输入 /<name> 来调用技能，或者根据 description 匹配意图自动调用。\
        \n调用时该技能的完整指令会注入上下文。"));
}
```

#### 6. `crates/oa-core/src/prompts/system.md` — 新增 Skill 使用说明

```markdown
## Skills（技能）

系统提供以下可调用技能（skills）。使用方式：
- 用户输入 `/<name>` 显式调用
- 根据你的判断，当用户意图匹配某个技能的 description 时主动调用
- 调用后该技能的完整指令会展开，指导你完成工作流
```

#### 7. Skill 加载时机

在 Tauri setup 阶段（`lib.rs`）和用户打开/切换项目时：

```rust
fn load_skills(workspace: &Path) -> SkillRegistry {
    let mut reg = SkillRegistry::new();
    // 1. 加载项目级 skills
    reg.load_from_dir(&workspace.join(".open-agent/skills"));
    // 2. 加载用户级 skills
    if let Some(home) = dirs::home_dir() {
        reg.load_from_dir(&home.join(".open-agent/skills"));
    }
    reg
}
```

调用处：`set_workspace` 命令中，workspace 变更后重新加载 skill registry。

### 注意事项

1. **不创建新的 Rust Tool** — skill 调用走引擎层的字符串匹配/注入，不占 tool schema quota。这跟 `plan_write`、`agent` 的拦截模式不同——skills 更轻量，本质只是 prompt 注入。

2. **与子 Agent 的关系** — 子 Agent 的 system prompt 里也应该有 skill 列表（如果 `allowed-tools` 允许），这样子 Agent 也能 `/search` 或 `/review`。

3. **命名冲突** — 用户级和项目级定义同名 skill 时，项目级覆盖用户级。

4. **错误处理** — YAML 解析失败时 `warn!` 日志记录，跳过该文件，不影响其他 skill 加载。

---

## 实施步骤（建议 4 个 commit）

### Commit 1: Skill 文件解析
- 新增 `crates/oa-core/src/skills/` 模块（`mod.rs` + `parser.rs`）
- `parse_skill_file()`: YAML frontmatter + Markdown body 解析
- `SkillRegistry::load_from_dir()`: 目录扫描
- 单元测试

### Commit 2: Skills 注入 system prompt
- `AppState` 新增 `skill_registry`
- `load_skills()` 函数
- `build_system_prompt` 注入 skill 列表
- `system.md` 新增使用说明

### Commit 3: Skill 调用识别
- 引擎层识别 `/<name>` 输入
- 查找匹配的 skill 并注入其 body
- 隐式调用：LLM 输出特殊标记后引擎注入对应 skill prompt

### Commit 4: 前端 `/help` 命令
- 输入 `/help` 列出所有可用 skills（name + description）
- 输入 `/<name>` 触发对应 skill

---

## 验证

1. 在项目 `.open-agent/skills/` 下创建一个测试 skill 文件
2. 打开项目，发送消息「/help」→ 看到 skill 列表
3. 发送消息「/<name>」→ 模型按 skill 的 prompt 执行
4. 发送匹配 description 的消息 → 模型主动调用该 skill
5. 修改 skill 文件 → 下次对话立即生效（无需重启应用）
