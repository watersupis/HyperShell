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
        "Settings" => "设置",
        "General" => "常规",
        "Security" => "安全",
        "Appearance" => "外观",
        "Terminal" => "终端",
        "SSH Keys" => "SSH 密钥",
        "Host Import" => "主机导入",
        "Plugins" => "插件",
        "Backup" => "备份",
        "Updates" => "更新",
        "About" => "关于",
        "System Logs" => "系统日志",
        "Host Monitor" => "主机性能监控",
        "SFTP File Manager" => "SFTP 文件管理",
        "Ops Center" => "运维管理",
        "Processes" => "进程",
        "Ports" => "端口",
        "Docker" => "Docker",
        "Tunnels" => "SSH 隧道",
        "Add Host" => "新增主机",
        "Edit Host" => "编辑主机",
        "Save" => "保存",
        "Cancel" => "取消",
        "Delete" => "删除",
        "Close" => "关闭",
        "Refresh" => "刷新",
        "Clear" => "清空",
        "Copy Config" => "复制配置",
        "Copied" => "已复制",
        "Quick Search" => "快速搜索",
        "Local Files" => "本地文件",
        "Remote Files" => "远程文件",
        "Upload" => "上传",
        "Download" => "下载",
        "Running" => "运行中",
        "Stopped" => "已停止",
        "Start" => "启动",
        "Stop" => "停止",
        "Restart" => "重启",
        "No hosts configured yet. Click + to add an SSH host." => {
            "尚未配置主机，点击 + 新增 SSH 主机"
        }
        _ => key,
    }
}
