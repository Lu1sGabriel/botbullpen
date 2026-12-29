//! Which window is in front of all others, whoever opened it, and the place of a monitor. Bevy and winit tell only about the
//! window of this program, and `size` of a monitor in winit 0.30 panics when somebody unplugs it at that moment.
//!
//! It is the only place of the program with `unsafe`, which the user approved on 2026-12-27 for these two things alone (ADR
//! 0005). It only reads, and never changes a window or a monitor. What the answers mean is decided in
//! [`when_to_animate`](super::when_to_animate).

use bevy::math::IRect;
use winit::monitor::MonitorHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only Windows is asked, and the tests")
)]
pub(super) enum WindowOwner {
    /// Also the dialog where the user picks a folder.
    ThisProgram,
    /// The desktop, the taskbar and the list of open windows.
    Shell,
    AnotherProgram,
}

/// What Windows tells about it, with no title and no name of a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only Windows is asked, and the tests")
)]
pub(super) struct WindowInFront {
    pub(super) owner: WindowOwner,
    /// In pixels of the monitors, as in [`place_of_monitor`].
    pub(super) place: IRect,
    pub(super) is_visible: bool,
    /// Maximized as any program can be, and not in full screen.
    pub(super) is_maximized_with_title: bool,
    /// Windows can show through it what is behind.
    pub(super) may_be_transparent: bool,
}

/// `None` when no window is in front, which happens for a moment between two of them, and when the system does not tell.
pub(super) fn window_in_front() -> Option<WindowInFront> {
    #[cfg(windows)]
    return windows_api::window_in_front();
    #[cfg(not(windows))]
    None
}

/// All of it, also what is below the taskbar. `None` when the system does not tell, as when the monitor is gone: the handle
/// says which one it was, and not that it is still there.
pub(super) fn place_of_monitor(monitor: &MonitorHandle) -> Option<IRect> {
    #[cfg(windows)]
    return windows_api::place_of_monitor(monitor);
    #[cfg(not(windows))]
    {
        let _ = monitor;
        None
    }
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Windows tells it only through its C functions, and the user approved it for this module"
)]
mod windows_api {
    use std::ffi::c_void;
    use std::process;

    use bevy::math::{IRect, IVec2};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetShellWindow, GetWindowInfo, GetWindowThreadProcessId, WINDOWINFO,
        WS_CAPTION, WS_EX_LAYERED, WS_MAXIMIZE, WS_VISIBLE,
    };
    use winit::monitor::MonitorHandle;
    use winit::platform::windows::MonitorHandleExtWindows;

    use super::{WindowInFront, WindowOwner};

    pub(super) fn window_in_front() -> Option<WindowInFront> {
        // SAFETY: it takes nothing and only returns a handle, which may be null and is checked below.
        let window = unsafe { GetForegroundWindow() };
        if window.is_invalid() {
            return None;
        }
        describe(window)
    }

    fn describe(window: HWND) -> Option<WindowInFront> {
        let mut info = WINDOWINFO {
            cbSize: u32::try_from(size_of::<WINDOWINFO>()).ok()?,
            ..WINDOWINFO::default()
        };
        // SAFETY: `info` is a whole `WINDOWINFO` of this function, with its size in `cbSize` as the documentation asks, and
        // nobody else uses it during the call. A window that closed since somebody asked for it is an error, and not a danger:
        // Windows checks the handle.
        unsafe { GetWindowInfo(window, &raw mut info) }.ok()?;
        Some(WindowInFront {
            owner: owner_of(window)?,
            place: rect_of(info.rcWindow),
            is_visible: info.dwStyle.contains(WS_VISIBLE),
            is_maximized_with_title: info.dwStyle.contains(WS_MAXIMIZE | WS_CAPTION),
            may_be_transparent: info.dwExStyle.contains(WS_EX_LAYERED),
        })
    }

    fn owner_of(window: HWND) -> Option<WindowOwner> {
        // SAFETY: it takes nothing and only returns a handle. Without a shell it is null, and then it has no process.
        let shell = unsafe { GetShellWindow() };
        let process = process_of(window)?;
        Some(if process == process::id() {
            WindowOwner::ThisProgram
        } else if process_of(shell) == Some(process) {
            WindowOwner::Shell
        } else {
            WindowOwner::AnotherProgram
        })
    }

    fn process_of(window: HWND) -> Option<u32> {
        let mut process = 0;
        // SAFETY: `process` is a number of this function that lives longer than the call, and Windows only writes in it. With
        // a handle that is null or not valid anymore, the answer is zero.
        let thread = unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
        (thread != 0).then_some(process)
    }

    /// winit only gives the handle that it already has, and asks nothing.
    pub(super) fn place_of_monitor(monitor: &MonitorHandle) -> Option<IRect> {
        place_of(HMONITOR(monitor.hmonitor() as *mut c_void))
    }

    fn place_of(monitor: HMONITOR) -> Option<IRect> {
        let mut info = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).ok()?,
            ..MONITORINFO::default()
        };
        // SAFETY: `info` is a whole `MONITORINFO` of this function, with its size in `cbSize` as the documentation asks, and
        // nobody else uses it during the call. A monitor that is gone is an error, and not a danger: Windows checks the handle.
        let is_answered = unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool();
        is_answered.then(|| rect_of(info.rcMonitor))
    }

    fn rect_of(place: RECT) -> IRect {
        IRect {
            min: IVec2::new(place.left, place.top),
            max: IVec2::new(place.right, place.bottom),
        }
    }

    #[cfg(test)]
    mod tests {
        use std::ptr;

        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

        use super::*;

        /// Handles that Windows never gave: nothing at that place of memory is ever read.
        fn invented_handles() -> [*mut c_void; 3] {
            [0, 1, 0x7fff_fff1].map(ptr::without_provenance_mut)
        }

        /// The desktop is a window that is always there, so this one tells that Windows really answers.
        #[test]
        fn the_desktop_is_a_visible_window_of_the_shell() {
            // SAFETY: as in `owner_of`.
            let desktop = unsafe { GetShellWindow() };
            if desktop.is_invalid() {
                // A computer that only builds may have no desktop.
                return;
            }
            let desktop = describe(desktop).unwrap();
            assert_eq!(desktop.owner, WindowOwner::Shell);
            assert!(desktop.is_visible);
            assert!(!desktop.is_maximized_with_title);
            assert!(desktop.place.min.cmplt(desktop.place.max).all());
        }

        #[test]
        fn a_window_that_is_gone_is_no_answer() {
            for handle in invented_handles() {
                assert_eq!(describe(HWND(handle)), None, "{handle:?}");
            }
        }

        /// As the one of a monitor that somebody unplugged between two questions.
        #[test]
        fn a_monitor_that_is_gone_is_no_answer() {
            for handle in invented_handles() {
                assert_eq!(place_of(HMONITOR(handle)), None, "{handle:?}");
            }
        }

        /// The main monitor begins at zero, and its size is also told by another function.
        #[test]
        fn the_place_of_the_main_monitor_has_the_taskbar_too() {
            // SAFETY: it takes two values and only returns a handle.
            let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
            if monitor.is_invalid() {
                // A computer that only builds may have no monitor.
                return;
            }
            // SAFETY: each one takes a value and returns a number.
            let size =
                unsafe { IVec2::new(GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
            assert!(size.cmpgt(IVec2::ZERO).all(), "{size}");
            let whole = IRect {
                min: IVec2::ZERO,
                max: size,
            };
            assert_eq!(place_of(monitor), Some(whole));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::path::{Path, PathBuf};

    /// The user approved it for this file alone, and `deny` would let any other one ask for its own exception.
    #[test]
    fn no_other_file_has_an_exception_for_unsafe() {
        let package = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = vec![package.join("build.rs")];
        for folder in ["src", "examples", "tests", "build"] {
            add_rust_files(&package.join(folder), &mut files);
        }
        assert!(files.len() > 100, "{}", files.len());
        files.retain(|file| fs::read_to_string(file).unwrap().contains("unsafe_code"));
        assert_eq!(files, [package.join("src/screen/window_in_front.rs")]);
    }

    fn add_rust_files(folder: &Path, files: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                add_rust_files(&path, files);
            } else if path.extension() == Some(OsStr::new("rs")) {
                files.push(path);
            }
        }
    }
}
