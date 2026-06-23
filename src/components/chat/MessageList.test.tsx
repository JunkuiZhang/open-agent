import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import MessageList from "./MessageList";
import { useChatStore } from "../../stores/chatStore";
import type { Message } from "../../types/chat";

vi.mock("../../lib/api", () => ({
  branchConversation: vi.fn(),
  getConversationHistory: vi.fn(),
  getWorkspace: vi.fn(),
}));

vi.mock("./TaskTree", () => ({
  default: () => null,
}));

vi.mock("react-syntax-highlighter", () => ({
  Prism: ({ children }: { children: string }) => <pre>{children}</pre>,
}));

vi.mock("react-syntax-highlighter/dist/esm/styles/prism", () => ({
  oneDark: {},
  oneLight: {},
}));

describe("MessageList file change summary", () => {
  beforeEach(() => {
    useChatStore.getState().resetSession();
    useChatStore.getState().setRightPanelOpen(false);
    useChatStore.getState().setActiveFileChange(null);
  });

  test("opens the right panel with the selected file change", async () => {
    const change = {
      path: "src/components/App.tsx",
      original: "old\n",
      modified: "new\n",
      added_lines: 1,
      removed_lines: 1,
      tool_call_id: "call_1",
      tool_name: "edit_file",
      timestamp: "2026-06-24T00:00:00Z",
    };
    const messages: Message[] = [
      {
        id: "assistant_1",
        role: "assistant",
        content: "已完成",
        fileChanges: [change],
        timestamp: Date.now(),
      },
    ];

    render(<MessageList messages={messages} isGenerating={false} />);
    await userEvent.click(screen.getByRole("button", { name: /App\.tsx/ }));

    const state = useChatStore.getState();
    expect(state.rightPanelOpen).toBe(true);
    expect(state.activeFileChange).toEqual(change);
  });
});
