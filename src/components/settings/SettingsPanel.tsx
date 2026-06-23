/**
 * 设置面板 — 模态窗，模型管理 + Agent 配置 + 基本设置。
 */
import { useEffect, useState } from "react";
import { getConfig, updateConfig } from "../../lib/api";
import { useChatStore } from "../../stores/chatStore";
import type { AppConfig, ModelProfile, AgentProfile, PermissionMode } from "../../types/config";

interface Props {
  onClose: () => void;
}

type Tab = "models" | "agent" | "general";

export default function SettingsPanel({ onClose }: Props) {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [tab, setTab] = useState<Tab>("models");
  const [saving, setSaving] = useState(false);
  const { setActiveModelName, setActiveAgentName } = useChatStore();

  useEffect(() => {
    getConfig().then(setConfig).catch(console.error);
  }, []);

  const handleSave = async () => {
    if (!config) return;
    setSaving(true);
    try {
      await updateConfig(config);
      if (config.models.length > 0) setActiveModelName(config.models[0].name);
      if (config.agents.length > 0) setActiveAgentName(config.agents[0].name);
      onClose();
    } catch (e) {
      console.error("保存失败：", e);
    } finally {
      setSaving(false);
    }
  };

  if (!config) {
    return (
      <div className="fixed inset-0 z-[60] flex items-center justify-center bg-black/50" onClick={onClose}>
        <div className="w-96 rounded-xl bg-[var(--color-bg)] p-6 shadow-xl" onClick={(e) => e.stopPropagation()}>
          加载中...
        </div>
      </div>
    );
  }

  const tabs: { key: Tab; label: string }[] = [
    { key: "models", label: "模型" },
    { key: "agent", label: "Agent" },
    { key: "general", label: "通用" },
  ];

  // 确保至少有一个模型
  const models = config.models.length > 0 ? config.models : [defaultModel()];
  const agents = config.agents.length > 0 ? config.agents : [defaultAgent()];

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center bg-black/50" onClick={onClose}>
      <div
        className="w-[540px] max-h-[85vh] overflow-y-auto rounded-xl bg-[var(--color-bg)] p-6 shadow-xl"
        onClick={(e) => e.stopPropagation()}
      >
        <h2 className="mb-4 text-lg font-bold">设置</h2>

        {/* Tab 导航 */}
        <div className="mb-4 flex gap-1 border-b border-[var(--color-border)]">
          {tabs.map((t) => (
            <button
              key={t.key}
              onClick={() => setTab(t.key)}
              className={`px-4 py-2 text-sm transition-colors ${
                tab === t.key
                  ? "border-b-2 border-[var(--color-accent)] font-medium text-[var(--color-accent)]"
                  : "text-[var(--color-text-secondary)] hover:text-[var(--color-text)]"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>

        {tab === "models" && (
          <ModelsSection
            models={models}
            onChange={(updated) => setConfig({ ...config, models: updated })}
          />
        )}

        {tab === "agent" && (
          <AgentSection
            agents={agents}
            models={models}
            onChange={(updated) => setConfig({ ...config, agents: updated })}
          />
        )}

        {tab === "general" && (
          <GeneralSection config={config} onChange={setConfig} />
        )}

        <div className="mt-4 flex justify-end gap-2 border-t border-[var(--color-border)] pt-4">
          <button
            onClick={onClose}
            className="rounded-lg border border-[var(--color-border)] px-4 py-2 text-sm hover:bg-[var(--color-border)]"
          >
            取消
          </button>
          <button
            onClick={handleSave}
            disabled={saving}
            className="rounded-lg bg-[var(--color-accent)] px-4 py-2 text-sm font-medium text-white hover:opacity-90 disabled:opacity-50"
          >
            {saving ? "保存中..." : "保存"}
          </button>
        </div>
      </div>
    </div>
  );
}

/** 模型管理 */
function ModelsSection({
  models,
  onChange,
}: {
  models: ModelProfile[];
  onChange: (m: ModelProfile[]) => void;
}) {
  const update = (i: number, patch: Partial<ModelProfile>) => {
    const next = [...models];
    next[i] = { ...next[i], ...patch };
    onChange(next);
  };
  const add = () => {
    const m = defaultModel();
    m.id = `model-${Date.now()}`;
    m.name = `新模型 ${models.length + 1}`;
    onChange([...models, m]);
  };
  const remove = (i: number) => {
    if (models.length <= 1) return;
    onChange(models.filter((_, idx) => idx !== i));
  };

  return (
    <div>
      {models.map((m, i) => (
        <div key={m.id} className="mb-3 rounded-lg border border-[var(--color-border)] p-3">
          <div className="mb-2 flex items-center justify-between">
            <input
              value={m.name}
              onChange={(e) => update(i, { name: e.target.value })}
              className="text-sm font-medium bg-transparent outline-none"
              placeholder="模型名称"
            />
            {models.length > 1 && (
              <button onClick={() => remove(i)} className="text-xs text-red-400 hover:text-red-600">删除</button>
            )}
          </div>
          <div className="space-y-2">
            <div className="flex gap-2">
              <div className="flex-1">
                <label className="text-xs text-[var(--color-text-secondary)]">API Key</label>
                <input
                  type="password" value={m.api_key}
                  onChange={(e) => update(i, { api_key: e.target.value })}
                  placeholder="sk-..." className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none focus:border-[var(--color-accent)]"
                />
              </div>
              <div className="flex-1">
                <label className="text-xs text-[var(--color-text-secondary)]">Base URL</label>
                <input
                  type="text" value={m.base_url}
                  onChange={(e) => update(i, { base_url: e.target.value })}
                  className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none focus:border-[var(--color-accent)]"
                />
              </div>
            </div>
            <div className="flex gap-2">
              <div className="flex-1">
                <label className="text-xs text-[var(--color-text-secondary)]">模型 ID</label>
                <input
                  type="text" value={m.model}
                  onChange={(e) => update(i, { model: e.target.value })}
                  className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none focus:border-[var(--color-accent)]"
                />
              </div>
              <div className="w-20">
                <label className="text-xs text-[var(--color-text-secondary)]">温度</label>
                <input
                  type="number" value={m.temperature} min={0} max={2} step={0.1}
                  onChange={(e) => update(i, { temperature: parseFloat(e.target.value) || 0.7 })}
                  className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none focus:border-[var(--color-accent)]"
                />
              </div>
              <div className="w-20">
                <label className="text-xs text-[var(--color-text-secondary)]">Max Tokens (K)</label>
                <input
                  type="number" value={Math.round(m.max_tokens / 1000)}
                  onChange={(e) => update(i, { max_tokens: (parseInt(e.target.value) || 4) * 1000 })}
                  className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none focus:border-[var(--color-accent)]"
                />
              </div>
              <div className="w-24">
                <label className="text-xs text-[var(--color-text-secondary)]">上下文窗口 (K)</label>
                <input
                  type="number" value={Math.round(m.context_window / 1000)}
                  onChange={(e) => update(i, { context_window: (parseInt(e.target.value) || 64) * 1000 })}
                  className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none focus:border-[var(--color-accent)]"
                />
              </div>
              <div className="w-24">
                <label className="text-xs text-[var(--color-text-secondary)]">推理深度</label>
                <select
                  value={m.reasoning_effort || ""}
                  onChange={(e) => update(i, { reasoning_effort: (e.target.value || undefined) as "high" | "max" | undefined })}
                  className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none focus:border-[var(--color-accent)]"
                >
                  <option value="">默认</option>
                  <option value="high">high</option>
                  <option value="max">max</option>
                </select>
              </div>
            </div>
          </div>
        </div>
      ))}
      <button onClick={add} className="w-full rounded-lg border border-dashed border-[var(--color-border)] py-2 text-xs text-[var(--color-text-secondary)] hover:border-[var(--color-accent)] hover:text-[var(--color-accent)]">
        + 添加模型
      </button>
    </div>
  );
}

/** Agent 管理 */
function AgentSection({
  agents,
  models,
  onChange,
}: {
  agents: AgentProfile[];
  models: ModelProfile[];
  onChange: (a: AgentProfile[]) => void;
}) {
  const update = (i: number, patch: Partial<AgentProfile>) => {
    const next = [...agents];
    next[i] = { ...next[i], ...patch };
    onChange(next);
  };

  return (
    <div>
      {agents.map((a, i) => (
        <div key={a.id} className="mb-3 rounded-lg border border-[var(--color-border)] p-3">
          <input
            value={a.name}
            onChange={(e) => update(i, { name: e.target.value })}
            className="mb-2 text-sm font-medium bg-transparent outline-none"
          />
          <div className="space-y-2">
            <div>
              <label className="text-xs text-[var(--color-text-secondary)]">使用模型</label>
              <select
                value={a.model_id}
                onChange={(e) => update(i, { model_id: e.target.value })}
                className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none"
              >
                {models.map((m) => (
                  <option key={m.id} value={m.id}>{m.name} ({m.model})</option>
                ))}
              </select>
            </div>
            <div>
              <label className="text-xs text-[var(--color-text-secondary)]">系统提示词</label>
              <textarea
                value={a.system_prompt} rows={3}
                onChange={(e) => update(i, { system_prompt: e.target.value })}
                className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none resize-none"
              />
            </div>
            <div className="flex gap-2">
              <div className="flex-1">
                <label className="text-xs text-[var(--color-text-secondary)]">最大工具轮次</label>
                <input type="number" value={a.max_tool_rounds}
                  onChange={(e) => update(i, { max_tool_rounds: parseInt(e.target.value) || 25 })}
                  className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none"
                />
              </div>
              <div className="flex-1">
                <label className="text-xs text-[var(--color-text-secondary)]">工具超时 (ms)</label>
                <input type="number" value={a.tool_timeout_ms}
                  onChange={(e) => update(i, { tool_timeout_ms: parseInt(e.target.value) || 30000 })}
                  className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none"
                />
              </div>
            </div>
            <div>
              <label className="text-xs text-[var(--color-text-secondary)]">权限模式</label>
              <select
                value={a.permission_mode || "auto"}
                onChange={(e) => update(i, { permission_mode: e.target.value as PermissionMode })}
                className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1 text-xs outline-none"
              >
                <option value="auto">自动批准 (Auto)</option>
                <option value="edit">编辑确认 (Edit)</option>
                <option value="plan">计划模式 (Plan)</option>
              </select>
            </div>
          </div>
        </div>
      ))}
    </div>
  );
}

/** 通用设置 */
function GeneralSection({
  config,
  onChange,
}: {
  config: AppConfig;
  onChange: (c: AppConfig) => void;
}) {
  return (
    <div className="space-y-4">
      <div>
        <label className="mb-1 block text-xs text-[var(--color-text-secondary)]">界面主题</label>
        <select
          value={useChatStore.getState().theme}
          onChange={(e) => useChatStore.getState().setTheme(e.target.value as any)}
          className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1.5 text-xs outline-none focus:border-[var(--color-accent)]"
        >
          <option value="light">浅色 (Light)</option>
          <option value="dark">深色 (Dark)</option>
          <option value="system">跟随系统 (System)</option>
        </select>
      </div>
      <div>
        <label className="mb-1 block text-xs text-[var(--color-text-secondary)]">保留最近消息数</label>
        <input type="number" value={config.context.keep_recent_messages}
          onChange={(e) => onChange({ ...config, context: { ...config.context, keep_recent_messages: parseInt(e.target.value) || 20 } })}
          className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-2 py-1.5 text-xs outline-none focus:border-[var(--color-accent)]"
        />
      </div>
    </div>
  );
}

function defaultModel(): ModelProfile {
  return {
    id: "default", name: "DeepSeek Chat", api_key: "",
    base_url: "https://api.deepseek.com/v1", model: "deepseek-chat",
    max_tokens: 4096, temperature: 0.7, context_window: 64000,
  };
}

function defaultAgent(): AgentProfile {
  return {
    id: "coder", name: "编程助手", model_id: "default",
    system_prompt: "", max_tool_rounds: 25, tool_timeout_ms: 30000,
    permission_mode: "auto",
  };
}
