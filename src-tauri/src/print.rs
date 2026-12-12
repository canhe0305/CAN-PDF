#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::{CStr, CString};
    use std::os::raw::c_char;

    extern "C" {
        fn canpdf_macos_print_pdf(
            bytes: *const u8,
            len: usize,
            title: *const c_char,
            out_error: *mut *mut c_char,
        ) -> bool;
        fn canpdf_macos_print_free_error(err: *mut c_char);
    }

    pub fn print_pdf_on_main_thread(bytes: &[u8], title: Option<&str>) -> Result<(), String> {
        let title_cstr = title
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .and_then(|t| CString::new(t).ok());
        let title_ptr = title_cstr
            .as_ref()
            .map_or(std::ptr::null(), |c| c.as_ptr());

        let mut err_ptr: *mut c_char = std::ptr::null_mut();
        let ok = unsafe { canpdf_macos_print_pdf(bytes.as_ptr(), bytes.len(), title_ptr, &mut err_ptr) };
        if ok {
            return Ok(());
        }

        let msg = if err_ptr.is_null() {
            "系统打印失败。".to_string()
        } else {
            let s = unsafe { CStr::from_ptr(err_ptr) }
                .to_string_lossy()
                .into_owned();
            unsafe { canpdf_macos_print_free_error(err_ptr) };
            s
        };
        Err(msg)
    }
}

#[tauri::command]
pub async fn print_pdf_native(
    window: tauri::Window,
    bytes: Vec<u8>,
    title: Option<String>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        window
            .run_on_main_thread(move || {
                let res = macos::print_pdf_on_main_thread(&bytes, title.as_deref());
                let _ = tx.send(res);
            })
            .map_err(|e| format!("无法调度到主线程执行打印：{e}"))?;

        tauri::async_runtime::spawn_blocking(move || {
            rx.recv()
                .map_err(|_| "打印任务未返回结果。".to_string())?
        })
        .await
        .map_err(|e| format!("等待打印结果失败：{e}"))?
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, bytes, title);
        Err("当前平台请直接使用内置 WebView 打印。".to_string())
    }
}
