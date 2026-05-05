/**
 * 设置面板 — 模态窗形式展示所有配置项。
 */
import { useEffect, useState } from "react";
import { getConfig, updateConfig } from "../../lib/api";
import type { AppConfig } from "../../types/config";

interface Props {
  onClose: () => void;
}

export default function SettingsPanel({ onClose }: Props) {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [apiKey, setApiKey] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    getConfig()
      .then((cfg) => {
        setConfig(cfg);
        setApiKey(cfg.llm.api_key);
      })
      .catch(console.error);
  }, []);

  const handleSave = async () => {
    if (!config) return;
    setSaving(true);
    try {
      const updated = {
        ...config,
        llm: { ...config.llm, api_key: apiKey },
      };
      await updateConfig(updated);
      setConfig(updated);
      alert("配置已保存");
    } catch (e) {
      console.error("保存配置失败：", e);
      alert("保存配置失败");
    } finally {
      setSaving(false);
    }
  };

  if (!config) {
    return (
      <div
        className="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
        onClick={onClose}
      >
        <div
          className="w-96 rounded-xl bg-[var(--color-bg)] p-6 shadow-xl"
          onClick={(e) => e.stopPropagation()}
        >
          加载中...
        </div>
      </div>
    );
  }

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
      onClick={onClose}
    >
      <div
        className="w-[480px] max-h-[80vh] overflow-y-auto rounded-xl bg-[var(--color-bg)] p-6 shadow-xl"
        onClick={(e) => e.stopPropagation()}
      >
        <h2 className="mb-4 text-lg font-bold">设置</h2>

        {/* LLM 配置 */}
        <section className="mb-4">
          <h3 className="mb-2 text-sm font-medium text-[var(--color-text-secondary)]">
            LLM 配置
          </h3>
          <label className="mb-1 block text-xs">API Key</label>
          <input
            type="password"
            value={apiKey}
            onChange={(e) => setApiKey(e.target.value)}
            placeholder="sk-..."
            className="mb-2 w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-3 py-2 text-sm outline-none focus:border-[var(--color-accent)]"
          />

          <label className="mb-1 block text-xs">模型</label>
          <input
            type="text"
            value={config.llm.model}
            onChange={(e) =>
              setConfig({
                ...config,
                llm: { ...config.llm, model: e.target.value },
              })
            }
            className="mb-2 w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-3 py-2 text-sm outline-none focus:border-[var(--color-accent)]"
          />

          <label className="mb-1 block text-xs">Base URL</label>
          <input
            type="text"
            value={config.llm.base_url}
            onChange={(e) =>
              setConfig({
                ...config,
                llm: { ...config.llm, base_url: e.target.value },
              })
            }
            className="mb-2 w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-3 py-2 text-sm outline-none focus:border-[var(--color-accent)]"
          />

          <div className="flex gap-2">
            <div className="flex-1">
              <label className="mb-1 block text-xs">
                温度 ({config.llm.temperature})
              </label>
              <input
                type="range"
                min="0"
                max="2"
                step="0.1"
                value={config.llm.temperature}
                onChange={(e) =>
                  setConfig({
                    ...config,
                    llm: {
                      ...config.llm,
                      temperature: parseFloat(e.target.value),
                    },
                  })
                }
                className="w-full"
              />
            </div>
            <div className="flex-1">
              <label className="mb-1 block text-xs">Max Tokens</label>
              <input
                type="number"
                value={config.llm.max_tokens}
                onChange={(e) =>
                  setConfig({
                    ...config,
                    llm: {
                      ...config.llm,
                      max_tokens: parseInt(e.target.value) || 4096,
                    },
                  })
                }
                className="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-3 py-2 text-sm outline-none focus:border-[var(--color-accent)]"
              />
            </div>
          </div>
        </section>

        {/* Agent 配置 */}
        <section className="mb-4">
          <h3 className="mb-2 text-sm font-medium text-[var(--color-text-secondary)]">
            Agent 配置
          </h3>
          <label className="mb-1 block text-xs">系统提示词</label>
          <textarea
            value={config.agent.system_prompt}
            onChange={(e) =>
              setConfig({
                ...config,
                agent: { ...config.agent, system_prompt: e.target.value },
              })
            }
            rows={3}
            placeholder="可选的系统提示词..."
            className="mb-2 w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-3 py-2 text-sm outline-none focus:border-[var(--color-accent)] resize-none"
          />

          <div className="flex gap-2">
            <div className="flex-1">
              <label className="mb-1 block text-xs">最大工具轮次</label>
              <input
                type="number"
                value={config.agent.max_tool_rounds}
                onChange={(e) =>
                  setConfig({
                    ...config,
                    agent: {
                      ...config.agent,
                      max_tool_rounds: parseInt(e.target.value) || 25,
                    },
                  })
                }
                className="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-3 py-2 text-sm outline-none focus:border-[var(--color-accent)]"
              />
            </div>
            <div className="flex-1">
              <label className="mb-1 block text-xs">工具超时 (ms)</label>
              <input
                type="number"
                value={config.agent.tool_timeout_ms}
                onChange={(e) =>
                  setConfig({
                    ...config,
                    agent: {
                      ...config.agent,
                      tool_timeout_ms: parseInt(e.target.value) || 30000,
                    },
                  })
                }
                className="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-3 py-2 text-sm outline-none focus:border-[var(--color-accent)]"
              />
            </div>
          </div>
        </section>

        {/* 操作按钮 */}
        <div className="flex justify-end gap-2">
          <button
            onClick={onClose}
            className="rounded-lg border border-[var(--color-border)] px-4 py-2 text-sm transition-colors hover:bg-[var(--color-border)]"
          >
            取消
          </button>
          <button
            onClick={handleSave}
            disabled={saving}
            className="rounded-lg bg-[var(--color-accent)] px-4 py-2 text-sm font-medium text-white hover:opacity-90 disabled:opacity-50 transition-opacity"
          >
            {saving ? "保存中..." : "保存"}
          </button>
        </div>
      </div>
    </div>
  );
}
