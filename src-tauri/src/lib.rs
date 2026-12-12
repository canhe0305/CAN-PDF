use tauri::Manager;

mod binary;
mod can_suite;
mod files;
mod font_subset;
mod fonts;
pub mod mcp;
mod pdf_engine;
pub mod pdf_ops;
mod plugins;
mod print;
pub mod system_ocr;

#[tauri::command]
fn app_minimize(window: tauri::Window) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn app_toggle_maximize(window: tauri::Window) -> Result<(), String> {
    if window.is_maximized().unwrap_or(false) {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        window.maximize().map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn app_close(window: tauri::Window) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 让 CAN HUB 和其他 CAN 应用能发现 CAN PDF（~/.can/apps/can-pdf.json）。
    can_suite::register_in_background();

    let app = tauri::Builder::default()
        .manage(system_ocr::Jobs::default())
        .manage(pdf_engine::PdfStore::default())
        .manage(files::OpenedFileQueue::from_env_args())
        .register_uri_scheme_protocol("canpdf", |ctx, request| {
            let store = ctx.app_handle().state::<pdf_engine::PdfStore>();
            let range = request
                .headers()
                .get("range")
                .and_then(|value| value.to_str().ok());
            pdf_engine::handle_protocol_request(&store, request.uri().path(), range)
        })
        .invoke_handler(tauri::generate_handler![
            system_ocr::system_ocr_status,
            system_ocr::system_ocr_recognize,
            fonts::list_system_fonts,
            fonts::read_system_font,
            font_subset::subset_font,
            font_subset::subset_system_font,
            files::read_local_pdf,
            files::write_local_pdf,
            files::get_launch_file,
            files::take_pending_open_files,
            pdf_engine::open_mmap_pdf,
            pdf_engine::close_mmap_pdf,
            pdf_engine::read_mmap_range,
            plugins::list_plugins,
            plugins::set_plugin_enabled,
            plugins::install_plugin_manifest,
            plugins::install_plugin_json,
            plugins::uninstall_plugin,
            plugins::invoke_cli_plugin,
            print::print_pdf_native,
            app_minimize,
            app_toggle_maximize,
            app_close,
        ])
        .build(tauri::generate_context!())
        .expect("CAN PDF 启动失败");

    app.run(|_app_handle, _event| {
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        if let tauri::RunEvent::Opened { urls } = _event {
            files::handle_opened_urls(_app_handle, urls);
        }
    });
}
