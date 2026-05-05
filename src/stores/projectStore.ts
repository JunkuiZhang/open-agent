/**
 * 项目上下文状态管理（Zustand）。
 * 管理项目结构信息和 Git 状态。
 */

import { create } from "zustand";

/** 项目上下文 */
export interface ProjectContext {
  root: string;
  fileTree: FileTreeNode[];
  buildConfigs: string[];
  readmePath: string | null;
}

/** 文件树节点 */
export interface FileTreeNode {
  name: string;
  path: string;
  isDir: boolean;
  children?: FileTreeNode[];
}

/** Git 状态 */
export interface GitStatus {
  branch: string;
  changes: GitChange[];
  recentCommits: CommitInfo[];
}

/** Git 变更 */
export interface GitChange {
  path: string;
  status: "added" | "modified" | "deleted" | "untracked";
}

/** 提交信息 */
export interface CommitInfo {
  hash: string;
  message: string;
  author: string;
  date: string;
}

interface ProjectState {
  projectContext: ProjectContext | null;
  gitStatus: GitStatus | null;
  isLoading: boolean;

  setProjectContext: (context: ProjectContext | null) => void;
  setGitStatus: (status: GitStatus | null) => void;
  setLoading: (isLoading: boolean) => void;
}

export const useProjectStore = create<ProjectState>((set) => ({
  projectContext: null,
  gitStatus: null,
  isLoading: false,

  setProjectContext: (projectContext) => set({ projectContext }),
  setGitStatus: (gitStatus) => set({ gitStatus }),
  setLoading: (isLoading) => set({ isLoading }),
}));
