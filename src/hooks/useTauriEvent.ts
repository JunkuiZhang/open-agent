/**
 * 通用 Tauri 事件监听 Hook。
 * 在组件挂载时注册监听，卸载时自动取消。
 * 使用 ref 保持 handler 稳定，仅在 event 名称变化时重新注册。
 */
import { useEffect, useRef } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export function useTauriEvent<T>(
  event: string,
  handler: (payload: T) => void,
): void {
  // 总是调用最新的 handler，但不重新注册监听器
  const handlerRef = useRef(handler);
  handlerRef.current = handler;

  // 稳定持有 unlisten 函数，确保清理时可用
  const unlistenRef = useRef<UnlistenFn | null>(null);

  useEffect(() => {
    let cancelled = false;

    const setup = async () => {
      const fn = await listen<T>(event, (e) => {
        if (!cancelled) handlerRef.current(e.payload);
      });
      // 如果在 await 期间已经取消，立即清理
      if (cancelled) {
        fn();
      } else {
        unlistenRef.current = fn;
      }
    };

    setup();

    return () => {
      cancelled = true;
      unlistenRef.current?.();
      unlistenRef.current = null;
    };
  }, [event]); // 仅依赖事件名，不依赖 handler
}
