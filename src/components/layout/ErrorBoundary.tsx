/**
 * 错误边界 — 捕获子组件渲染异常，显示降级 UI，防止白屏。
 */
import { Component, type ReactNode } from "react";

interface Props {
  children: ReactNode;
  fallback?: ReactNode;
}

interface State {
  error: Error | null;
}

export default class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: { componentStack: string }) {
    console.error("ErrorBoundary caught:", error, info.componentStack);
  }

  render() {
    if (this.state.error) {
      return (
        this.props.fallback ?? (
          <div className="flex items-center justify-center h-full p-8">
            <div className="text-center max-w-md">
              <p className="text-sm text-[var(--color-text-secondary)] mb-2">
                消息渲染出错
              </p>
              <p className="text-xs text-[var(--color-text-secondary)] opacity-60 mb-4 font-mono">
                {this.state.error.message}
              </p>
              <button
                onClick={() => this.setState({ error: null })}
                className="text-xs text-[var(--color-accent)] hover:underline"
              >
                重试
              </button>
            </div>
          </div>
        )
      );
    }
    return this.props.children;
  }
}
