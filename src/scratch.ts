import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";

async function test() {
  const win = getCurrentWindow();
  const size = await win.innerSize();
  const factor = await win.scaleFactor();
  const logical = size.toLogical(factor);
  await win.setSize(new LogicalSize(logical.width + 600, logical.height));
}
