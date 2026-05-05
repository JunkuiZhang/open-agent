/**
 * 主布局容器 — 侧边栏 + 主内容 + 状态栏的三栏网格布局。
 */
import { type ReactNode } from "react";
import Sidebar from "./Sidebar";
import StatusBar from "./StatusBar";

export default function AppShell({ children }: { children: ReactNode }) {
  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[var(--color-bg)] text-[var(--color-text)]">
      {/* 左侧边栏 */}
      <Sidebar />
      {/* 主内容区 */}
      <div className="flex flex-1 flex-col min-w-0">
        <main className="flex-1 overflow-hidden">{children}</main>
        <StatusBar />
      </div>
    </div>
  );
}
