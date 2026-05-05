/**
 * 配置状态管理（Zustand）。
 * 管理应用配置的加载、保存和默认值重置。
 */

import { create } from "zustand";
import type { AppConfig } from "../types/config";

interface ConfigState {
  config: AppConfig | null;
  isLoading: boolean;
  isSaving: boolean;
  error: string | null;

  setConfig: (config: AppConfig) => void;
  setLoading: (isLoading: boolean) => void;
  setSaving: (isSaving: boolean) => void;
  setError: (error: string | null) => void;
}

export const useConfigStore = create<ConfigState>((set) => ({
  config: null,
  isLoading: false,
  isSaving: false,
  error: null,

  setConfig: (config) => set({ config }),
  setLoading: (isLoading) => set({ isLoading }),
  setSaving: (isSaving) => set({ isSaving }),
  setError: (error) => set({ error }),
}));
