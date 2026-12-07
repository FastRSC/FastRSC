//! What the window asks of the system beyond Slint: its icons at each size, being raised, and whether a tray shows.

use slint::winit_030::WinitWindowAccessor;

/// The desktop's name for the launcher (the Flatpak's id): Wayland's app id and X11's window class, which the desktop
/// entries name.
pub const APP_ID: &str = "io.github.fastrsc.Launcher";

/// The window's icons from the program's own icon resource, each at the size its place takes: on Windows the title bar's
/// small one and the taskbar's large one, from the icon at every size the program carries (windows/icon.rc). Elsewhere
/// the window's `icon` stands.
pub fn icons(w: &slint::Window) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::HiDpi::GetSystemMetricsForDpi;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SM_CXICON, SM_CXSMICON};
        use winit::platform::windows::{IconExtWindows, WindowExtWindows};
        w.with_winit_window(|w| {
            let dpi = (w.scale_factor() * 96.0).round() as u32;
            let at = |metric| {
                let n = unsafe { GetSystemMetricsForDpi(metric, dpi) }.max(16) as u32;
                winit::window::Icon::from_resource(1, Some(winit::dpi::PhysicalSize::new(n, n))).ok()
            };
            w.set_window_icon(at(SM_CXSMICON));
            w.set_taskbar_icon(at(SM_CXICON));
        });
    }
    #[cfg(not(windows))]
    let _ = w;
}

/// `child` placed over the middle of `parent`, as a dialog opens; where the system lets a window place itself.
pub fn centre_on(child: &slint::Window, parent: &slint::Window) {
    let (p, ps, cs) = (parent.position(), parent.size(), child.size());
    child.set_position(slint::PhysicalPosition::new(
        p.x + (ps.width as i32 - cs.width as i32) / 2,
        p.y + (ps.height as i32 - cs.height as i32) / 2,
    ));
}

/// The window shown, un-minimised, raised and focused, from a tray too.
pub fn raise(w: &slint::Window) {
    let _ = w.show();
    w.set_minimized(false);
    w.with_winit_window(|w| {
        w.set_visible(true);
        w.set_minimized(false);
        w.focus_window();
    });
}

/// Whether the desktop shows tray icons: a StatusNotifierItem host registered on Linux; always elsewhere.
#[cfg(target_os = "linux")]
pub fn tray_host() -> bool {
    let probe = || -> zbus::Result<bool> {
        let c = zbus::blocking::Connection::session()?;
        let p = zbus::blocking::Proxy::new(
            &c,
            "org.kde.StatusNotifierWatcher",
            "/StatusNotifierWatcher",
            "org.kde.StatusNotifierWatcher",
        )?;
        p.get_property::<bool>("IsStatusNotifierHostRegistered")
    };
    probe().unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
pub fn tray_host() -> bool {
    true
}
