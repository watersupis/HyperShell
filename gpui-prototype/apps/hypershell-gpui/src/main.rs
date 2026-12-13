use gpui::{
    AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowDecorations,
    WindowOptions, px, size,
};
use hypershell_ui::{EmbeddedAssets, HyperShellWorkspace};

fn main() {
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
