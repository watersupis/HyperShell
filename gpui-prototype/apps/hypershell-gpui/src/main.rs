use clap::Parser;
use gpui::{
    AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowDecorations,
    WindowOptions, px, size,
};
use hypershell_storage::Storage;
use hypershell_ui::{EmbeddedAssets, HyperShellWorkspace};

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
}

fn main() {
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

    Application::new().with_assets(EmbeddedAssets).run(|cx| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_decorations: Some(WindowDecorations::Client),
            titlebar: Some(TitlebarOptions {
                title: Some("HyperShell".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            ..Default::default()
        };

        cx.open_window(options, |window, cx| {
            window.set_window_title("HyperShell");
            cx.new(|cx| HyperShellWorkspace::new(window, cx))
        })
        .expect("Failed to open HyperShell GPUI window");
    });
}
