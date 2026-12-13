use clap::Parser;
use gpui::{
    AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowDecorations,
    WindowOptions, px, size,
};
use hypershell_storage::Storage;
use hypershell_ui::{EmbeddedAssets, HyperShellWorkspace, LaunchMode};

#[derive(Parser, Debug)]
#[command(name = "hypershell-gpui", version, about = "HyperShell Native Rust + GPUI Terminal")]
struct Cli {
    /// Run headless MCP server only without opening any GUI window
    #[arg(long)]
    mcp_only: bool,

    /// Override MCP bind host (e.g. 127.0.0.1 or 0.0.0.0)
    #[arg(long)]
    mcp_host: Option<String>,

    /// Override MCP listen port
    #[arg(long)]
    mcp_port: Option<u16>,

    /// Launch directly into standalone SFTP File Manager mode (no default terminal)
    #[arg(long)]
    sftp_only: bool,

    /// Optional SSH host name or ID to auto-open when using --sftp-only
    #[arg(long)]
    host: Option<String>,
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let log_path = hypershell_core::config_dir().join("crash.log");
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let bt = std::backtrace::Backtrace::force_capture();
        let entry = format!("=== PANIC ===\n{info}\n{bt}\n\n");
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, entry.as_bytes()));
    }));
}

fn main() {
    install_panic_hook();
    let cli = Cli::parse();

    if cli.mcp_only {
        let storage = Storage::open_default().expect("Failed to open HyperShell SQLite database");
        let mut settings = storage.load_settings();
        if let Some(host) = cli.mcp_host {
            settings.mcp.host = host;
        }
        if let Some(port) = cli.mcp_port {
            settings.mcp.port = port;
        }
        println!(
            "[HyperShell MCP] Listening on http://{}:{}/mcp (headless --mcp-only mode)",
            settings.mcp.host, settings.mcp.port
        );
        let _ = storage.append_log(
            "INFO",
            "mcp",
            &format!(
                "Started headless --mcp-only server on http://{}:{}/mcp",
                settings.mcp.host, settings.mcp.port
            ),
            None,
        );
        hypershell_ssh::runtime()
            .block_on(hypershell_mcp::run_mcp_server_blocking(storage, settings.mcp))
            .expect("MCP server exited with error");
        return;
    }

    let launch_mode = if cli.sftp_only {
        LaunchMode::SftpOnly { host: cli.host }
    } else {
        LaunchMode::Normal
    };
    let window_title = if matches!(launch_mode, LaunchMode::SftpOnly { .. }) {
        "HyperShell SFTP"
    } else {
        "HyperShell"
    };

    Application::new().with_assets(EmbeddedAssets).run(move |cx| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_decorations: Some(WindowDecorations::Client),
            titlebar: Some(TitlebarOptions {
                title: Some(window_title.into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            ..Default::default()
        };

        let mode = launch_mode.clone();
        cx.open_window(options, move |window, cx| {
            window.set_window_title(window_title);
            cx.new(|cx| HyperShellWorkspace::new_with_mode(mode, window, cx))
        })
        .expect("Failed to open HyperShell GPUI window");
    });
}
