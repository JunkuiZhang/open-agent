# Memory 系统重构设计

参考 Claude Code 的记忆系统，从单文件草稿本升级为多文件结构化知识库。

---

## 当前状态

- 单个 `.open-agent/memory/MEMORY.md`，所有记忆塞一起，自由格式
- `memory.md`（prompt 指南）写好了但从未注入
- 模型写记忆时格式随意，读记忆时一次全量注入

## 目标架构

```
.open-agent/memory/
├── MEMORY.md              ← 索引（始终注入上下文）
├── user-preference.md     ← 一条记忆一个文件
├── project-convention.md
├── feedback-testing.md
└── reference-linear.md
```

### 四个特性

| | 当前 | 目标 |
|------|------|------|
| 存储 | 单文件 | 一记忆一文件（frontmatter + body） |
| 索引 | 就是内容本身 | MEMORY.md 每行 `- [标题](file.md) — 摘要` |
| 注入 | 全量 | 仅注入索引（200行/25KB上限），模型按需 read_file |
| 格式 | 自由 | YAML frontmatter（name / description / type） |
| 分类 | 无 | user / feedback / project / reference |
| 交叉引用 | 无 | `[[related-memory]]` 链接 |
| 提取 | 模型自觉 | 模型自觉（Phase 2 自动提取） |

---

## 记忆文件格式

```markdown
---
name: user-preference-testing
description: 集成测试必须用真实数据库，不 mock
type: feedback
---

集成测试必须使用真实数据库，不要 mock。

**Why:** 上季度 mock 测试通过但生产环境迁移失败。

**How to apply:** 审查测试时确保数据库操作使用真实连接。

## 相关
- [[project-convention]]
```

### Frontmatter 字段

| 字段 | 必填 | 说明 |
|------|------|------|
| `name` | ✅ | kebab-case 文件名（不含 .md） |
| `description` | ✅ | 一句话摘要（出现在 MEMORY.md 索引中） |
| `type` | ✅ | user / feedback / project / reference |
| `metadata.tags` | ❌ | 逗号分隔的标签（用于模型手工过滤） |

---

## MEMORY.md 索引

MEMORY.md 只存索引，不存正文：

```markdown
- [用户偏好 TypeScript](user-preference-typescript.md) — strict 模式，新文件必须启用
- [集成测试策略](feedback-testing.md) — 必须用真实数据库，不 mock
- [合并冻结](project-freeze.md) — 2026-03-05 起冻结非关键合并
- [Bug 追踪](reference-linear.md) — 流水线 bug 在 Linear INGEST 项目
```

不超过 200 行或 25KB，超出时截断并附加警告。

---

## 实施步骤（3 个 commit）

### Commit 1: 新格式 + 索引生成

- `load_memories()` 函数：扫描目录，解析所有 `.md` 文件（skip MEMORY.md），返回 `Vec<MemoryEntry>`
- `build_memory_index()` 函数：生成 MEMORY.md 索引文本
- 更新 `memory.md` prompt 指南，描述新格式和保存流程

**不需要新代码解析 frontmatter**——复用 `skills/parser.rs` 的 `parse_skill_file` 逻辑（几乎一样）。

### Commit 2: 注入方式修改

- 改 `build_system_prompt`：不再全量注入 `<memory>`，改为注入 `memory.md`（指南）+ MEMORY.md（索引）
- 模型的工作流变为：看索引 → 判断相关性 → `read_file` 读具体记忆 → 应用

### Commit 3: 存量迁移 + 写入工具

- 首次加载时检测旧格式（单文件含多段内容）→ 自动拆分为多文件
- 更新 `memory.md` 中的写入指南：先读索引 → 写新文件 → 更新索引 → 删除旧文件

---

## 改 vs 不改的决策

| Claude Code 有 | 我们 | 理由 |
|---------------|------|------|
| 自动提取（后台 Agent 分析对话） | ❌ 不做 | 模型主动写已经够用，自动提取有隐私顾虑 |
| AutoDream（定期整合/修剪） | ❌ 不做 | 需长时间运行，桌面应用场景不适合 |
| Sonnet 相关性过滤 | ❌ 不做 | DeepSeek 模型本身也能做语义判断，索引 200 行内模型自己扫就行 |
| 多文件存储 | ✅ 做 | 核心收益——防止记忆膨胀、可管理 |
| MEMORY.md 索引 | ✅ 做 | 核心收益——上下文可控 |
| 四种分类 | ✅ 做 | 四分类成本为零，帮助模型组织记忆 |

---

## 验证

1. 在空项目发送「记住：这个项目用 pnpm 不用 npm」
2. 检查 `.open-agent/memory/user-preference-pnpm.md` 已创建且有 frontmatter
3. 检查 MEMORY.md 有新行 `- [pnpm 偏好](user-preference-pnpm.md)`
4. 新会话 — 模型在系统提示中看到索引，用户问包管理时自动读对应记忆文件
5. 发送「忘记关于 pnpm 的记忆」→ 文件删除 + 索引更新
