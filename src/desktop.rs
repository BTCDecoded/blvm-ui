#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("commons-node desktop container is only built for Windows.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() {
    if let Err(e) = win_app::run() {
        win_app::show_error_box("Commons Node", &format!("Commons Node could not start:\n\n{e}"));
        std::process::exit(1);
    }
}

#[cfg(windows)]
mod win_app {
    use anyhow::{anyhow, Result};
    use blvm_ui_next::host::{save_all_feeds, start_host};
    use blvm_ui_next::managed;
    use blvm_ui_next::settings::Mode;
    use std::ffi::OsStr;
    use std::fs::OpenOptions;
    use std::net::SocketAddr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::ptr;
    use std::sync::mpsc;
    use std::time::Duration;
    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::window::{Icon as WindowIcon, WindowBuilder};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, MessageBoxW, SetForegroundWindow, ShowWindow, MB_ICONERROR, MB_OK, SW_RESTORE,
        SW_SHOW, SW_SHOWNORMAL,
    };
    use wry::{NewWindowResponse, WebContext, WebViewBuilder};

    const APP_TITLE: &str = "Commons Node";
    const SINGLE_INSTANCE_MUTEX: &str = "Local\\BitcoinCommons.CommonsNode.Desktop";
    const ICON_32_RGBA: &[u8] = include_bytes!("../deploy/windows/icon-32.rgba");
    const ICON_64_RGBA: &[u8] = include_bytes!("../deploy/windows/icon-64.rgba");

    enum UserEvent {
        Menu(MenuEvent),
        Tray(TrayIconEvent),
    }

    struct InstanceGuard(HANDLE);

    impl Drop for InstanceGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    pub fn run() -> Result<()> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("--version" | "-V" | "version") => {
                use std::io::Write;
                let mut out = std::io::stdout().lock();
                let _ = writeln!(out, "commons-node {} (blvm-ui-next)", env!("CARGO_PKG_VERSION"));
                let _ = out.flush();
                return Ok(());
            }
            _ => {}
        }

        // Single-instance check: if Commons Node is already running (even hidden in the tray),
        // bring its window to the front and exit cleanly.
        let _instance_guard = match acquire_single_instance() {
            Some(guard) => guard,
            None => {
                focus_existing_window();
                return Ok(());
            }
        };

        init_logging();

        let listen: SocketAddr = std::env::var("BLVM_UI_LISTEN")
            .unwrap_or_else(|_| "127.0.0.1:3849".into())
            .parse()?;

        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<SocketAddr, String>>(1);
        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();

        let backend_thread = std::thread::Builder::new()
            .name("commons-node-host".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("Failed to start async runtime: {e}")));
                        return;
                    }
                };
                rt.block_on(async move {
                    let host = match start_host(listen, true, Mode::Managed).await {
                        Ok(h) => h,
                        Err(e) => {
                            let _ = ready_tx.send(Err(format!("{e}")));
                            return;
                        }
                    };
                    let _ = ready_tx.send(Ok(host.addr));

                    tokio::select! {
                        r = host.server => {
                            if let Err(e) = r {
                                tracing::error!("console server task ended: {e}");
                            }
                        }
                        _ = shutdown_rx => {
                            save_all_feeds(&host.state).await;
                            tracing::info!("commons-node shutting down; block history saved");
                            let _ = tokio::time::timeout(
                                Duration::from_secs(15),
                                managed::shutdown(&host.state),
                            )
                            .await;
                        }
                    }
                });
            })?;

        let addr = ready_rx
            .recv_timeout(Duration::from_secs(15))
            .map_err(|_| anyhow!("Timed out waiting for local console host to start"))?
            .map_err(|e| anyhow!("{e}"))?;
        let app_url = format!("http://{addr}/");
        tracing::info!("Commons Node desktop UI connecting to {app_url}");

        let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
        let proxy_menu = event_loop.create_proxy();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {
            let _ = proxy_menu.send_event(UserEvent::Menu(event));
        })));
        let proxy_tray = event_loop.create_proxy();
        TrayIconEvent::set_event_handler(Some(move |event| {
            let _ = proxy_tray.send_event(UserEvent::Tray(event));
        }));

        let win_icon = WindowIcon::from_rgba(ICON_64_RGBA.to_vec(), 64, 64).ok();
        let window = WindowBuilder::new()
            .with_title(APP_TITLE)
            .with_inner_size(LogicalSize::new(1280.0, 840.0))
            .with_min_inner_size(LogicalSize::new(420.0, 600.0))
            .with_window_icon(win_icon)
            .build(&event_loop)
            .map_err(|e| anyhow!("Failed to create application window: {e}"))?;

        let data_dir = webview_data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let mut web_context = WebContext::new(Some(data_dir));

        let allowed_port = addr.port();
        let webview = WebViewBuilder::new_with_web_context(&mut web_context)
            .with_url(&app_url)
            .with_background_color((5, 5, 5, 255))
            .with_navigation_handler(move |nav_url| {
                if is_local_console_url(&nav_url, allowed_port) {
                    true
                } else {
                    if nav_url.starts_with("http://") || nav_url.starts_with("https://") {
                        open_external_url(&nav_url);
                    }
                    false
                }
            })
            .with_new_window_req_handler(move |req_url, _features| {
                if req_url.starts_with("http://") || req_url.starts_with("https://") {
                    open_external_url(&req_url);
                }
                NewWindowResponse::Deny
            })
            .build(&window);

        let _webview = match webview {
            Ok(wv) => Some(wv),
            Err(e) => {
                tracing::error!("WebView2 initialization failed: {e}");
                show_error_box(
                    APP_TITLE,
                    &format!(
                        "Commons Node requires Microsoft Edge WebView2 Runtime to display its window.\n\n\
                         Details: {e}\n\n\
                         Opening Commons Node in your default browser instead ({app_url})."
                    ),
                );
                window.set_visible(false);
                open_external_url(&app_url);
                None
            }
        };

        // System tray menu so closing the window leaves a syncing node running in the background.
        let open_item = MenuItem::new("Open Commons Node", true, None);
        let browser_item = MenuItem::new("Open in Browser", true, None);
        let quit_item = MenuItem::new("Quit Commons Node", true, None);
        let open_id = open_item.id().clone();
        let browser_id = browser_item.id().clone();
        let quit_id = quit_item.id().clone();

        let tray_menu = Menu::new();
        let _ = tray_menu.append(&open_item);
        let _ = tray_menu.append(&browser_item);
        let _ = tray_menu.append(&PredefinedMenuItem::separator());
        let _ = tray_menu.append(&quit_item);

        let mut tray_icon = TrayIconImage::from_rgba(ICON_32_RGBA.to_vec(), 32, 32)
            .ok()
            .and_then(|icon| {
                TrayIconBuilder::new()
                    .with_tooltip(APP_TITLE)
                    .with_menu(Box::new(tray_menu))
                    .with_icon(icon)
                    .build()
                    .ok()
            });

        let has_tray = tray_icon.is_some();
        let has_webview = _webview.is_some();
        let mut shutdown_tx = Some(shutdown_tx);
        let mut backend_thread = Some(backend_thread);

        let mut begin_quit = move |control_flow: &mut ControlFlow| {
            // Drop tray icon immediately so Windows removes it from the taskbar cleanly.
            let _ = tray_icon.take();
            if let Some(tx) = shutdown_tx.take() {
                let _ = tx.send(());
            }
            if let Some(handle) = backend_thread.take() {
                let _ = handle.join();
            }
            *control_flow = ControlFlow::Exit;
        };

        event_loop.run(move |event, _, control_flow| {
            *control_flow = ControlFlow::Wait;
            match event {
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => {
                    if has_tray {
                        // Hide to system tray so closing the window does not interrupt node sync.
                        window.set_visible(false);
                    } else {
                        begin_quit(control_flow);
                    }
                }
                Event::UserEvent(UserEvent::Menu(ev)) => {
                    if ev.id == open_id {
                        if has_webview {
                            restore_window(&window);
                        } else {
                            open_external_url(&app_url);
                        }
                    } else if ev.id == browser_id {
                        open_external_url(&app_url);
                    } else if ev.id == quit_id {
                        window.set_visible(false);
                        begin_quit(control_flow);
                    }
                }
                Event::UserEvent(UserEvent::Tray(ev)) => match ev {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        if has_webview {
                            restore_window(&window);
                        } else {
                            open_external_url(&app_url);
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        });
    }

    fn restore_window(window: &tao::window::Window) {
        window.set_visible(true);
        window.set_minimized(false);
        window.set_focus();
    }

    fn is_local_console_url(url: &str, port: u16) -> bool {
        let rest = match url.strip_prefix("http://") {
            Some(r) => r,
            None => return false,
        };
        let authority = rest.split('/').next().unwrap_or("");
        authority == format!("127.0.0.1:{port}")
            || authority == format!("localhost:{port}")
            || authority == format!("[::1]:{port}")
    }

    fn webview_data_dir() -> PathBuf {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(local).join("Commons Node").join("WebView2");
        }
        blvm_ui_next::settings::default_data_root().join("WebView2")
    }

    fn desktop_log_path() -> Option<PathBuf> {
        let base = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(|p| PathBuf::from(p).join("Commons Node"))
            .unwrap_or_else(blvm_ui_next::settings::default_data_root);
        let _ = std::fs::create_dir_all(&base);
        Some(base.join("desktop.log"))
    }

    fn init_logging() {
        let filter = tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "blvm_ui_next=info,commons_node=info".into());
        if let Some(path) = desktop_log_path() {
            // Keep log file bounded across long runs.
            if std::fs::metadata(&path).is_ok_and(|m| m.len() > 5 * 1024 * 1024) {
                let _ = std::fs::write(&path, b"");
            }
            if let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) {
                let _ = tracing_subscriber::fmt()
                    .with_env_filter(filter)
                    .with_ansi(false)
                    .with_writer(std::sync::Mutex::new(file))
                    .try_init();
                return;
            }
        }
        let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn acquire_single_instance() -> Option<InstanceGuard> {
        let name = to_wide(SINGLE_INSTANCE_MUTEX);
        unsafe {
            let handle = CreateMutexW(ptr::null(), 0, name.as_ptr());
            if handle.is_null() {
                return Some(InstanceGuard(ptr::null_mut()));
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                return None;
            }
            Some(InstanceGuard(handle))
        }
    }

    fn focus_existing_window() {
        let title = to_wide(APP_TITLE);
        unsafe {
            let hwnd = FindWindowW(ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
    }

    fn open_external_url(url: &str) {
        let op = to_wide("open");
        let target = to_wide(url);
        unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                ptr::null(),
                ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    pub fn show_error_box(title: &str, message: &str) {
        let t = to_wide(title);
        let m = to_wide(message);
        unsafe {
            MessageBoxW(ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
        }
    }
}
