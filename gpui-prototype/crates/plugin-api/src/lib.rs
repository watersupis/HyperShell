use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginCategory {
    Builtin,
    External,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginDescriptor {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(skip)]
    pub root_dir: Option<PathBuf>,
}

/// Unified Rust trait implemented by every built-in and external HyperShell plugin crate.
pub trait HyperShellPlugin: Send + Sync {
    fn descriptor(&self) -> PluginDescriptor;

    fn category(&self) -> PluginCategory {
        if self.descriptor().builtin {
            PluginCategory::Builtin
        } else {
            PluginCategory::External
        }
    }
}
