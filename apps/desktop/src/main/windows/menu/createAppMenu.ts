import { app, Menu } from "electron";

/**
 * Creates and sets the application menu.
 * On macOS, adds the standard app-name menu (About, Hide, Quit)
 * and Window menu (Minimize, Zoom, Close).
 * The menu is hidden on Windows (custom titlebar) but accelerators still work.
 */
export function createAppMenu(locale: "en" | "zh-CN" = "en"): void {
  const isMac = process.platform === "darwin";
  const label = (en: string, zh: string) => locale === "zh-CN" ? zh : en;

  const template: Electron.MenuItemConstructorOptions[] = [
    ...(isMac
      ? [
          {
            label: app.name,
            submenu: [
              { role: "about" as const },
              { type: "separator" as const },
              { role: "hide" as const },
              { role: "hideOthers" as const },
              { role: "unhide" as const },
              { type: "separator" as const },
              { role: "quit" as const },
            ],
          },
        ]
      : []),
    {
      label: label("Edit", "编辑"),
      submenu: [
        { label: label("Undo", "撤销"), role: "undo" },
        { label: label("Redo", "重做"), role: "redo" },
        { type: "separator" },
        { label: label("Cut", "剪切"), role: "cut" },
        { label: label("Copy", "复制"), role: "copy" },
        { label: label("Paste", "粘贴"), role: "paste" },
        { label: label("Select All", "全选"), role: "selectAll" },
      ],
    },
    {
      label: label("View", "视图"),
      submenu: [
        {
          label: label("Zoom In", "放大"),
          accelerator: "CmdOrCtrl+Shift+=",
          role: "zoomIn",
        },
        {
          label: label("Zoom Out", "缩小"),
          accelerator: "CmdOrCtrl+Shift+-",
          role: "zoomOut",
        },
        {
          label: label("Reset Zoom", "重置缩放"),
          accelerator: "CmdOrCtrl+Shift+0",
          role: "resetZoom",
        },
        { type: "separator" },
        {
          label: label("Toggle Developer Tools", "切换开发者工具"),
          accelerator: "F12",
          role: "toggleDevTools",
        },
        {
          label: label("Reload", "重新加载"),
          accelerator: "CmdOrCtrl+Shift+R",
          role: "reload",
        },
      ],
    },
    ...(isMac
      ? [
          {
            label: label("Window", "窗口"),
            submenu: [
              { role: "minimize" as const },
              { role: "zoom" as const },
              { type: "separator" as const },
              { role: "close" as const },
              { type: "separator" as const },
              { role: "front" as const },
            ],
          },
        ]
      : []),
  ];

  const menu = Menu.buildFromTemplate(template);
  Menu.setApplicationMenu(menu);
}
