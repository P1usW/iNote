fn main() {
    // App commands are otherwise available to every local webview.
    let manifest = tauri_build::AppManifest::new().commands(&[
        "workspace",
        "system_window",
        "set_shortcut",
        "github_sync",
        "save_export",
        "notifications_enabled",
        "open_link",
        "is_installed_macos_app",
        "send_http",
        "cancel_http",
        "autostart",
        "sync_widget",
        "auxiliary",
        "aux_ready",
        "studio",
        "audio_chunk",
        "widget_ready",
        "widget_rendered",
        "widget_action",
    ]);

    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to build iNote")
}
