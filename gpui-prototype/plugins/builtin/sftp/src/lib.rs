use hypershell_plugin_api::{HyperShellPlugin, PluginDescriptor};
pub use hypershell_ssh::sftp::{
    sftp_backup_and_delete, sftp_compress_paths, sftp_download_file_with_progress,
    sftp_extract_archive, sftp_upload_file_with_progress,
};
pub use hypershell_ssh::{
    RemoteFileEntry, sftp_chmod, sftp_download_file, sftp_list_dir, sftp_mkdir, sftp_read_file,
    sftp_remove, sftp_rename, sftp_upload_file, sftp_write_file,
};

pub struct SftpPlugin;

impl HyperShellPlugin for SftpPlugin {
    fn descriptor(&self) -> PluginDescriptor {
        let mut desc: PluginDescriptor =
            serde_json::from_str(include_str!("../plugin.json")).expect("valid sftp plugin.json");
        desc.builtin = true;
        desc
    }
}
