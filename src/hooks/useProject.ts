/**
 * 项目上下文 Hook。
 * 加载项目结构信息和 Git 状态。
 */

import { useEffect, useCallback } from "react";
import { useProjectStore } from "../stores/projectStore";
import { getProjectContext, getGitStatus } from "../lib/api";

export function useProject(path: string) {
  const {
    projectContext,
    gitStatus,
    isLoading,
    setProjectContext,
    setGitStatus,
    setLoading,
  } = useProjectStore();

  const load = useCallback(async () => {
    if (!path) return;
    setLoading(true);
    try {
      const [ctx, git] = await Promise.all([
        getProjectContext(path),
        getGitStatus(path),
      ]);
      setProjectContext(ctx);
      setGitStatus(git);
    } catch (err) {
      console.error("加载项目上下文失败：", err);
    } finally {
      setLoading(false);
    }
  }, [path, setProjectContext, setGitStatus, setLoading]);

  useEffect(() => {
    load();
  }, [load]);

  const refresh = useCallback(async () => {
    await load();
  }, [load]);

  return {
    project: projectContext,
    gitStatus,
    isLoading,
    refresh,
  };
}
