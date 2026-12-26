//! What only the PC apps need: one window at a time, its size remembered, links in the usual browser, the
//! webcam for the card scanner, and an entry in the applications menu for the AppImage.

/// Opens a web page in the browser. False: not done here, the interface asks the opener plugin.
/// (Linux: the browser must not inherit what the AppImage, or `linux_gpu`, set for this app.)
#[tauri::command]
pub fn open_link(url: String) -> bool {
    #[cfg(target_os = "linux")]
    if url.starts_with("https://") || url.starts_with("http://") {
        return linux::host_command("xdg-open").arg(url).spawn().map(linux::forget).is_ok();
    }
    let _ = url;
    false
}

/// The AppImage in the applications menu: null when the app does not run from one.
#[tauri::command]
pub fn menu_entry() -> Option<bool> {
    #[cfg(target_os = "linux")]
    return linux::menu_entry();
    #[cfg(not(target_os = "linux"))]
    None
}

#[tauri::command]
pub fn set_menu_entry(on: bool) -> crate::error::Result<()> {
    #[cfg(target_os = "linux")]
    linux::set_menu_entry(on)?;
    let _ = on;
    Ok(())
}

/// The web engine's own report on how it draws (webkit://gpu), in a window of its own: which graphics chip, and
/// whether pages are drawn by it or by the processor.
#[tauri::command]
pub async fn graphics_report(app: tauri::AppHandle) -> crate::error::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        if let Some(w) = app.get_webview_window("graphics") {
            let _ = w.set_focus();
            return Ok(());
        }
        let url = "webkit://gpu".parse().expect("a valid address");
        tauri::WebviewWindowBuilder::new(&app, "graphics", tauri::WebviewUrl::External(url))
            .title("Khonsu: graphics")
            .inner_size(900.0, 900.0)
            .build()
            .map_err(|e| crate::error::Error::Other(e.to_string()))?;
    }
    let _ = app;
    Ok(())
}

#[cfg(target_os = "linux")]
pub mod linux {
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};

    const ICON: &[u8] = include_bytes!("../icons/128x128@2x.png");
    const ID: &str = "fr.madwar.deckbuilder";

    /// The AppImage file this app was started from.
    fn appimage() -> Option<PathBuf> {
        std::env::var_os("APPDIR")?;
        std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file())
    }

    /// A list of paths (`a:b:c`) without those inside the AppImage; None when nothing is left.
    pub fn without(list: &str, appdir: &str) -> Option<String> {
        let kept: Vec<&str> = list.split(':').filter(|p| !p.is_empty() && !Path::new(p).starts_with(appdir)).collect();
        (!kept.is_empty()).then(|| kept.join(":"))
    }

    /// A program of the system, started as if from outside this app.
    pub fn host_command(program: &str) -> Command {
        let mut c = Command::new(program);
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        for k in ["__EGL_VENDOR_LIBRARY_FILENAMES", "WEBKIT_DISABLE_DMABUF_RENDERER"] {
            if std::env::var_os(crate::linux_gpu::CHOSEN).is_some() {
                c.env_remove(k);
            }
        }
        c.env_remove(crate::linux_gpu::CHOSEN);
        // Not from inside the AppImage's folder, which would stay in use after the app closes.
        if let Some(home) = std::env::var_os("HOME").filter(|h| Path::new(h).is_dir()) {
            c.current_dir(home);
        }
        let Ok(appdir) = std::env::var("APPDIR") else { return c };
        for (k, v) in std::env::vars() {
            if v.contains(&appdir) {
                match without(&v, &appdir) {
                    Some(rest) => c.env(&k, rest),
                    None => c.env_remove(&k),
                };
            }
        }
        for k in ["APPDIR", "APPIMAGE", "ARGV0", "OWD", "GTK_THEME", "GDK_BACKEND", "PYTHONHOME", "PYTHONDONTWRITEBYTECODE"] {
            c.env_remove(k);
        }
        c
    }

    /// Waits for it elsewhere, so that it does not stay behind as a zombie.
    pub fn forget(mut child: Child) {
        std::thread::spawn(move || child.wait());
    }

    fn data_home() -> Option<PathBuf> {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share")))
    }

    /// The menu entry. `Exec` is quoted as the desktop entry specification asks.
    pub fn desktop_entry(exec: &str, icon: &str) -> String {
        let mut quoted = String::new();
        for ch in exec.chars() {
            match ch {
                // Once for the quotes, once for the key's own escapes.
                '"' | '`' | '$' => quoted.extend(['\\', '\\', ch]),
                '\\' => quoted.push_str("\\\\\\\\"),
                '%' => quoted.push_str("%%"),
                _ => quoted.push(ch),
            }
        }
        format!(
            "[Desktop Entry]\nType=Application\nName=Khonsu\nGenericName=MTG Commander Deckbuilder\n\
             GenericName[fr]=Decks Commander de MTG\nComment=Magic: The Gathering collection and Commander deck manager\n\
             Comment[fr]=Collection Magic: The Gathering et decks Commander\nExec=\"{quoted}\"\nIcon={icon}\n\
             Categories=Game;CardGame;\nKeywords=magic;mtg;commander;edh;deck;\nTerminal=false\nStartupWMClass=deckbuilder\n"
        )
    }

    fn files() -> Option<(PathBuf, PathBuf)> {
        let d = data_home()?;
        Some((d.join(format!("applications/{ID}.desktop")), d.join(format!("icons/hicolor/256x256/apps/{ID}.png"))))
    }

    pub fn menu_entry() -> Option<bool> {
        appimage()?;
        Some(files()?.0.is_file())
    }

    pub fn set_menu_entry(on: bool) -> std::io::Result<()> {
        let Some((entry, icon)) = files() else { return Ok(()) };
        if !on {
            for f in [entry, icon] {
                if f.exists() {
                    std::fs::remove_file(f)?;
                }
            }
            return Ok(());
        }
        let Some(app) = appimage() else { return Ok(()) };
        for f in [&entry, &icon] {
            std::fs::create_dir_all(f.parent().unwrap_or(Path::new("/")))?;
        }
        std::fs::write(&icon, ICON)?;
        std::fs::write(&entry, desktop_entry(&app.to_string_lossy(), &icon.to_string_lossy()))
    }

    /// The menu entry follows the AppImage when a newer one, or one moved elsewhere, is started.
    pub fn refresh_menu_entry() {
        if menu_entry() == Some(true) {
            let _ = set_menu_entry(true);
        }
    }

    /// The scanner's webcam: WebKitGTK refuses every camera unless the app answers. The interface is the app's
    /// own and asks only when the scan screen opens; sound and screen recording stay refused.
    pub fn allow_camera(window: &tauri::WebviewWindow) {
        use webkit2gtk::glib::prelude::*;
        use webkit2gtk::{HardwareAccelerationPolicy, PermissionRequestExt, SettingsExt, UserMediaPermissionRequest, UserMediaPermissionRequestExt, WebViewExt};
        let _ = window.with_webview(|w| {
            let view = w.inner();
            if let Some(s) = WebViewExt::settings(&view) {
                s.set_enable_media_stream(true);
                // Drawn by the graphics chip whenever there is one, not only when a page asks for it (older versions).
                s.set_hardware_acceleration_policy(HardwareAccelerationPolicy::Always);
            }
            view.connect_permission_request(|_, request| {
                let Some(r) = request.downcast_ref::<UserMediaPermissionRequest>() else { return false };
                if r.is_for_video_device() && !r.is_for_audio_device() {
                    r.allow();
                } else {
                    r.deny();
                }
                true
            });
        });
    }

    /// The packer names a folder without GStreamer's scanner (webcam, sounds): the right one, if it is there.
    /// SAFETY: like `linux_gpu::choose`, only at start-up, before any other thread exists.
    pub unsafe fn find_media_scanner() {
        const KEY: &str = "GST_PLUGIN_SCANNER_1_0";
        let (Some(appdir), Some(named)) = (std::env::var_os("APPDIR"), std::env::var_os(KEY)) else { return };
        let there = Path::new(&appdir).join("usr/lib/gstreamer-1.0/gst-plugin-scanner");
        if !Path::new(&named).exists() && there.exists() {
            unsafe { std::env::set_var(KEY, there) };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn leaves_the_appimage_behind() {
            let d = "/tmp/.mount_Khonsu";
            assert_eq!(without("/tmp/.mount_Khonsu/usr/lib:/usr/lib", d).as_deref(), Some("/usr/lib"));
            assert_eq!(without("/tmp/.mount_Khonsu/usr/lib:", d), None);
            assert_eq!(without("/tmp/.mount_Khonsu2/usr:/a", d).as_deref(), Some("/tmp/.mount_Khonsu2/usr:/a"));
        }
        #[test]
        fn quotes_the_path_in_the_menu_entry() {
            let e = desktop_entry("/home/me/My apps/100%/Khonsu.AppImage", "/i.png");
            assert!(e.contains("\nExec=\"/home/me/My apps/100%%/Khonsu.AppImage\"\n"), "{e}");
            println!("{e}");
            assert!(desktop_entry("/a$b", "").contains("Exec=\"/a\\\\$b\"\n"));
        }
    }
}
