/**
 * 配置操作 Hook。
 * 封装配置的加载和保存逻辑。
 */

import { useEffect, useCallback } from "react";
import { useConfigStore } from "../stores/configStore";
import { getConfig, updateConfig } from "../lib/api";
import type { AppConfig } from "../types/config";

export function useConfig() {
  const { config, isLoading, error, setConfig, setLoading, setError } =
    useConfigStore();

  // 挂载时加载配置
  useEffect(() => {
    const load = async () => {
      setLoading(true);
      try {
        const cfg = await getConfig();
        setConfig(cfg);
      } catch (err) {
        setError(String(err));
      } finally {
        setLoading(false);
      }
    };
    load();
  }, [setConfig, setLoading, setError]);

  // 保存配置
  const saveConfig = useCallback(
    async (cfg: AppConfig) => {
      setLoading(true);
      try {
        await updateConfig(cfg);
        setConfig(cfg);
      } catch (err) {
        setError(String(err));
      } finally {
        setLoading(false);
      }
    },
    [setConfig, setLoading, setError],
  );

  return {
    config,
    isLoading,
    error,
    saveConfig,
  };
}
