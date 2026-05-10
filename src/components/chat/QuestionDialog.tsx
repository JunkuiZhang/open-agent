/**
 * 模型提问对话框 — 用户选择答案后返回给模型。
 */
import { useState } from "react";
import { answerQuestion } from "../../lib/api";

interface Option {
  label: string;
  description: string;
}

interface QuestionEvent {
  question: string;
  options: Option[];
  multiSelect: boolean;
}

interface Props {
  question: QuestionEvent;
  onDone: () => void;
}

export default function QuestionDialog({ question, onDone }: Props) {
  const [selected, setSelected] = useState<string[]>([]);
  const [otherText, setOtherText] = useState("");

  const toggle = (label: string) => {
    if (question.multiSelect) {
      setSelected((prev) =>
        prev.includes(label) ? prev.filter((l) => l !== label) : [...prev, label]
      );
    } else {
      setSelected([label]);
    }
  };

  const handleSubmit = async () => {
    const answers = selected.length > 0 ? selected : otherText ? [otherText] : [];
    await answerQuestion({ answers }).catch(console.error);
    onDone();
  };

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center bg-black/30">
      <div className="w-[420px] max-w-[90vw] rounded-xl border border-[var(--color-border)] bg-[var(--color-bg)] p-5 shadow-xl">
        <h3 className="mb-3 text-sm font-medium text-[var(--color-text)]">
          {question.question}
        </h3>

        <div className="space-y-2 mb-4">
          {question.options.map((opt) => {
            const isSelected = selected.includes(opt.label);
            return (
              <button
                key={opt.label}
                onClick={() => toggle(opt.label)}
                className={`w-full rounded-lg border px-4 py-3 text-left transition-colors ${
                  isSelected
                    ? "border-[var(--color-accent)] bg-[var(--color-accent)]/10"
                    : "border-[var(--color-border)] hover:bg-[var(--color-bg-secondary)]"
                }`}
              >
                <div className="text-sm font-medium text-[var(--color-text)]">{opt.label}</div>
                {opt.description && (
                  <div className="mt-0.5 text-xs text-[var(--color-text-secondary)]">
                    {opt.description}
                  </div>
                )}
              </button>
            );
          })}
        </div>

        <div className="flex items-center justify-between">
          <input
            type="text"
            value={otherText}
            onChange={(e) => setOtherText(e.target.value)}
            placeholder="或输入自定义回答..."
            className="flex-1 rounded-lg border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-3 py-1.5 text-xs text-[var(--color-text)] outline-none focus:border-[var(--color-accent)]"
          />
          <button
            onClick={handleSubmit}
            disabled={selected.length === 0 && !otherText.trim()}
            className="ml-2 rounded-lg bg-[var(--color-accent)] px-4 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90 disabled:opacity-40"
          >
            回答
          </button>
        </div>
      </div>
    </div>
  );
}
