use hypershell_plugin_api::{HyperShellPlugin, PluginDescriptor};
pub use hypershell_ssh::{TunnelHandle, start_local_tunnel};

pub struct TunnelsPlugin;

impl HyperShellPlugin for TunnelsPlugin {
    fn descriptor(&self) -> PluginDescriptor {
        let mut desc: PluginDescriptor = serde_json::from_str(include_str!("../plugin.json"))
            .expect("valid tunnels plugin.json");
        desc.builtin = true;
        desc
    }
}
