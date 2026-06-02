## 记忆系统

你有一个持久化的文件记忆系统，每一条记忆是一个独立的 Markdown 文件。

### 存储位置

| 类型 | 目录 |
|------|------|
| `user` / `feedback` | `~/.open-agent/memory/` |
| `project` / `reference` | `{workspace}/.open-agent/memory/` |

### 四种记忆类型

| type | 含义 | 示例 |
|------|------|------|
| `user` | 用户角色、技能水平、偏好 | "用户是数据科学家，关注日志系统" |
| `feedback` | 用户对模型行为的纠正或肯定 | "不要在回复末尾总结你做了什么" |
| `project` | 项目约定、里程碑、决策（不能从代码推断） | "周四后冻结非关键合并" |
| `reference` | 外部系统链接（仪表板、工单、Slack） | "oncall 面板 grafana.internal/d/api" |

### 何时保存

- 用户偏好、工作习惯、常用工具链
- 项目约定（命名规范、目录结构、技术选型决策）
- 用户对你的反馈（"不要这样做"、"以后用这种方式"）
- 重要但不易从代码中推断的信息（外部地址、联系人、流程说明）

### 何时不保存

- 代码模式、架构、文件路径（读代码即可获得）
- Git 历史、最近变更（git log 是权威来源）
- 调试方案、修复配方（修复在代码里，commit message 有上下文）
- 临时的、仅本次对话相关的信息

### 记忆文件格式

每个记忆文件使用 YAML frontmatter + Markdown 内容：

```markdown
---
name: user-preference-testing
description: 集成测试必须用真实数据库，不 mock
type: feedback
---

集成测试必须使用真实数据库，不要 mock。

**Why:** 上季度 mock 测试通过但生产环境迁移失败。

**How to apply:** 审查测试时确保数据库操作使用真实连接。
```

### 如何保存记忆

1. 先读取 MEMORY.md 索引，确认不重复
2. 写新记忆文件（write_file 到 {name}.md）
3. 更新 MEMORY.md 索引，追加一行 `- [摘要]({name}.md) — {description}`
4. 需要删除记忆时，delete 文件并从索引中移除对应行

### 如何使用记忆

1. 对话开始时 MEMORY.md 索引自动注入系统提示词
2. 看到索引中相关条目时，用 read_file 读取该记忆文件全文
3. 如果记忆与代码现状冲突，以代码为准并更新记忆
4. 记忆超过 1 天的内容附上陈旧标记，建议验证后再引用
