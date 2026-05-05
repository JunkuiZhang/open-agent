/**
 * 通用 Tauri 事件监听 Hook。
 * 在组件挂载时注册监听，卸载时自动取消。
 */

import { useEffect } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/**
 * 监听 Tauri 事件，组件卸载时自动取消。
 * @param event 事件名称（如 "agent:token"）
 * @param handler 事件处理函数
 */
export function useTauriEvent<T>(
  event: string,
  handler: (payload: T) => void,
): void {
  useEffect(() => {
    let unlisten: UnlistenFn | undefined;

    const setup = async () => {
      unlisten = await listen<T>(event, (e) => {
        handler(e.payload);
      });
    };

    setup();

    return () => {
      if (unlisten) unlisten();
    };
  }, [event, handler]);
}
