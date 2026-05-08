/**
 * 主布局容器 — 侧边栏 + 主内容 + 状态栏的三栏网格布局。
 */
import { type ReactNode } from "react";
import Sidebar from "./Sidebar";
import StatusBar from "./StatusBar";
import DiffCanvas from "./DiffCanvas";
import TitleBar from "./TitleBar";

export default function AppShell({ children }: { children: ReactNode }) {
  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[var(--color-bg)] text-[var(--color-text)]">
      <TitleBar />
      <div className="flex flex-1 overflow-hidden min-h-0">
        {/* 左侧边栏 (包含 Radar 和 History) */}
        <Sidebar />
        
        {/* 中间主内容区 (Chat Stream) */}
        <main className="flex flex-1 flex-col min-w-0 relative">
          {children}
        </main>
        
        {/* 右侧画布区 (Diffs) */}
        <DiffCanvas />
      </div>
      
      {/* 底部状态栏 */}
      <StatusBar />
    </div>
  );
}
