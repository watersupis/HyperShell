use anyhow::Result;
use hypershell_core::SshHostEntry;
use hypershell_plugin_api::{HyperShellPlugin, PluginDescriptor};
use hypershell_ssh::exec_ssh_command;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: String,
    pub state: String,
    pub ports: String,
}

pub fn fetch_docker_containers(host: &SshHostEntry) -> Result<Vec<DockerContainer>> {
    let cmd = r#"docker ps -a --format '{{.ID}}||{{.Names}}||{{.Image}}||{{.Status}}||{{.State}}||{{.Ports}}' 2>&1"#;
    let out = exec_ssh_command(host, cmd, 15)?;
    if out.exit_code != 0 {
        anyhow::bail!("{}", out.stdout.trim());
    }
    let mut list = Vec::new();
    for line in out.stdout.lines() {
        let parts: Vec<&str> = line.split("||").collect();
        if parts.len() >= 6 {
            list.push(DockerContainer {
                id: parts[0].to_string(),
                name: parts[1].to_string(),
                image: parts[2].to_string(),
                status: parts[3].to_string(),
                state: parts[4].to_string(),
                ports: parts[5].to_string(),
            });
        }
    }
    Ok(list)
}

pub fn docker_action(host: &SshHostEntry, container_id: &str, action: &str) -> Result<String> {
    let safe_action = match action {
        "start" | "stop" | "restart" => action,
        _ => anyhow::bail!("Unsupported docker action: {}", action),
    };
    let out = exec_ssh_command(host, &format!("docker {safe_action} {container_id}"), 20)?;
    if out.exit_code == 0 {
        Ok(format!("docker {safe_action} {container_id} ok"))
    } else {
        anyhow::bail!("{}", out.stderr.trim())
    }
}

pub struct DockerManagerPlugin;

impl HyperShellPlugin for DockerManagerPlugin {
    fn descriptor(&self) -> PluginDescriptor {
        let mut desc: PluginDescriptor = serde_json::from_str(include_str!("../plugin.json"))
            .expect("valid docker-manager plugin.json");
        desc.builtin = false;
        desc
    }
}
