/**
 * 主布局容器 — 侧边栏 + 主内容 + 状态栏的三栏网格布局。
 */
import { type ReactNode } from "react";
import Sidebar from "./Sidebar";
import StatusBar from "./StatusBar";
import DiffCanvas from "./DiffCanvas";
import TitleBar from "./TitleBar";
import ErrorBoundary from "./ErrorBoundary";

export default function AppShell({ children }: { children: ReactNode }) {
  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[var(--color-bg)] text-[var(--color-text)]">
      {/* 左侧边栏 (包含 Radar 和 History)，贯穿全高 */}
      <Sidebar />
      
      {/* 右侧主内容容器 */}
      <div className="flex flex-1 flex-col overflow-hidden min-w-0">
        <TitleBar />
        
        <div className="flex flex-1 overflow-hidden min-h-0">
          {/* 中间主内容区 (Chat Stream) */}
          <main className="flex flex-1 flex-col min-w-0 relative">
            <ErrorBoundary>{children}</ErrorBoundary>
          </main>
          
          {/* 右侧画布区 (Diffs) */}
          <DiffCanvas />
        </div>
        
        {/* 底部状态栏 */}
        <StatusBar />
      </div>
    </div>
  );
}
