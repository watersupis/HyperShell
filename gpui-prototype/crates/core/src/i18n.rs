use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Locale {
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en")]
    En,
}

pub fn t(locale: Locale, key: &'static str) -> &'static str {
    if locale == Locale::En {
        return key;
    }
    match key {
        "Local" => "本地",
        "Hosts" => "主机",
        "New" => "新建",
        "Rescan" => "重新扫描",
        "UNGROUPED" => "UNGROUPED",
        "Local Shells" => "本地终端",
        "SSH Hosts" => "SSH 主机",
        "Reload" => "刷新",
        "Split" => "分屏",
        "Close Split" => "关闭分屏",
        "Light" => "浅色",
        "Dark" => "深色",
        "Sidebar" => "侧边栏",
        "Ready" => "就绪",
        "sessions" => "个会话",
        "Click a local shell or SSH host in the sidebar to open a terminal." => {
            "点击左侧的本地终端或 SSH 主机以打开会话"
        }
        "Copied selection" => "已复制选中内容",
        "Theme" => "主题",
        "Hosts config" => "主机配置",
        _ => key,
    }
}
