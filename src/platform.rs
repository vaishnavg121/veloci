//! The few things that only Windows can do. On other systems they do nothing,
//! which is enough for trying out the interface there.

/// The local time as hours, minutes and seconds, and the date in words.
pub struct Clock {
    pub hour: u32,
    pub minute: u32,
    pub date: String,
    /// For file names.
    pub stamp: String,
}

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn clock([year, month, weekday, day, hour, minute, second]: [u32; 7]) -> Clock {
    let date = format!("{}, {day} {}", DAYS[weekday as usize % 7], MONTHS[(month as usize + 11) % 12]);
    Clock { hour, minute, date, stamp: format!("{year}-{month:02}-{day:02} {hour:02}.{minute:02}.{second:02}") }
}

#[cfg(windows)]
mod system {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};

    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DwmSetWindowAttribute,
    };
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_NOREPEAT, MOD_WIN, RegisterHotKey, VK_OEM_3};
    use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetMessageW, IsIconic, MSG, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
        WM_HOTKEY,
    };

    /// Windows wants text as 16-bit units that end with a zero.
    fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain([0]).collect()
    }

    /// The window's number, which Windows asks for in every call about it.
    #[derive(Clone, Copy)]
    pub struct Window(isize);

    impl Window {
        pub fn of(context: &eframe::CreationContext<'_>) -> Option<Self> {
            match context.window_handle().ok()?.as_raw() {
                RawWindowHandle::Win32(handle) => Some(Self(handle.hwnd.get())),
                _ => None,
            }
        }

        fn set(self, attribute: i32, value: u32) {
            // `unsafe` because we pass a raw pointer, which Rust can't check. It
            // points at a local value that outlives the call, with the right size.
            // Older versions of Windows refuse attributes they don't know.
            unsafe {
                DwmSetWindowAttribute(self.0 as HWND, attribute as u32, (&raw const value).cast(), 4);
            }
        }

        /// Rounds the corners, tints the edge, and puts frosted glass behind the
        /// window if it is see-through.
        pub fn style(self, edge: eframe::egui::Color32, dark: bool, glass: bool) {
            const ROUND: u32 = 2;
            const PLAIN: u32 = 1;
            const ACRYLIC: u32 = 3;
            self.set(DWMWA_WINDOW_CORNER_PREFERENCE, ROUND);
            self.set(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
            // Windows stores colours as blue, green, red.
            self.set(DWMWA_BORDER_COLOR, u32::from_be_bytes([0, edge.b(), edge.g(), edge.r()]));
            self.set(DWMWA_SYSTEMBACKDROP_TYPE, if glass { ACRYLIC } else { PLAIN });
        }

        /// Windows key + ` shows or hides the window, wherever you are.
        ///
        /// Windows sends the key to the thread that asked for it, so this one
        /// does nothing but wait. If another program has the key, it just ends.
        pub fn listen_for_summon(self) {
            std::thread::spawn(move || unsafe {
                if RegisterHotKey(null_mut(), 1, MOD_WIN | MOD_NOREPEAT, VK_OEM_3 as u32) == 0 {
                    return;
                }
                let window = self.0 as HWND;
                let mut message: MSG = std::mem::zeroed();
                while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                    if message.message != WM_HOTKEY {
                        continue;
                    }
                    if GetForegroundWindow() == window {
                        ShowWindow(window, SW_MINIMIZE);
                    } else {
                        if IsIconic(window) != 0 {
                            ShowWindow(window, SW_RESTORE);
                        }
                        SetForegroundWindow(window);
                    }
                }
            });
        }
    }

    fn shell_open(verb: &str, target: impl AsRef<std::ffi::OsStr>, arguments: &str) -> bool {
        let (verb, target, arguments) = (wide(verb), wide(target), wide(arguments));
        // The texts live until the end of this function, so the pointers stay good.
        let result =
            unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), arguments.as_ptr(), null(), SW_SHOWNORMAL) };
        result as isize > 32
    }

    /// Opens a web page or a file with the program that Windows has for it.
    pub fn open(target: &str) {
        shell_open("open", target, "");
    }

    /// Starts Veloci again as administrator. Windows asks you first.
    pub fn open_as_admin(arguments: &[String]) -> bool {
        let quoted: Vec<String> = arguments.iter().map(|a| format!("\"{}\"", a.trim_end_matches('\\'))).collect();
        std::env::current_exe().is_ok_and(|program| shell_open("runas", program, &quoted.join(" ")))
    }

    pub fn is_admin() -> bool {
        unsafe { IsUserAnAdmin() != 0 }
    }

    pub fn now() -> super::Clock {
        let t = unsafe {
            let mut time = std::mem::zeroed();
            GetLocalTime(&mut time);
            time
        };
        super::clock([t.wYear, t.wMonth, t.wDayOfWeek, t.wDay, t.wHour, t.wMinute, t.wSecond].map(u32::from))
    }

    /// Your first name as on the sign-in screen, if you are who signed in there.
    pub fn your_name() -> Option<String> {
        let machine = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE);
        let key = machine.open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\LogonUI").ok()?;
        let account: String = key.get_value("LastLoggedOnSAMUser").ok()?;
        let user = std::env::var("USERNAME").ok()?;
        if !account.rsplit('\\').next()?.eq_ignore_ascii_case(&user) {
            return None;
        }
        let name: String = key.get_value("LastLoggedOnDisplayName").ok()?;
        name.split_whitespace().next().map(str::to_owned)
    }

    const MENUS: [&str; 2] = [r"Software\Classes\Directory\Background\shell\Veloci", r"Software\Classes\Directory\shell\Veloci"];

    fn root() -> winreg::RegKey {
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
    }

    pub fn in_explorer_menu() -> bool {
        root().open_subkey(MENUS[0]).is_ok()
    }

    /// Adds or removes "Open in Veloci" when you right-click a folder. It only
    /// touches your own user's settings, so it needs no administrator.
    pub fn set_explorer_menu(on: bool) -> std::io::Result<()> {
        // Left over from when the app was called Nila.
        for menu in MENUS {
            let _ = root().delete_subkey_all(menu.replace("Veloci", "Nila"));
        }
        let program = std::env::current_exe()?.to_string_lossy().into_owned();
        for menu in MENUS {
            if on {
                let (key, _) = root().create_subkey(menu)?;
                key.set_value("", &"Open in Veloci")?;
                key.set_value("Icon", &program)?;
                let (command, _) = key.create_subkey("command")?;
                command.set_value("", &format!("\"{program}\" -d \"%V.\""))?;
            } else if root().open_subkey(menu).is_ok() {
                root().delete_subkey_all(menu)?;
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod system {
    #[derive(Clone, Copy)]
    pub struct Window;

    impl Window {
        pub fn of(_: &eframe::CreationContext<'_>) -> Option<Self> {
            Some(Self)
        }
        pub fn style(self, _: eframe::egui::Color32, _dark: bool, _glass: bool) {}
        pub fn listen_for_summon(self) {}
    }

    pub fn open(target: &str) {
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
    pub fn open_as_admin(_: &[String]) -> bool {
        false
    }
    pub fn is_admin() -> bool {
        false
    }
    /// The time in Greenwich, worked out from the seconds since 1970.
    pub fn now() -> super::Clock {
        let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let days = seconds / 86_400;
        let (mut year, mut left) = (1970, days as u32);
        let leap = |y: u32| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
        while left >= 365 + leap(year) as u32 {
            left -= 365 + leap(year) as u32;
            year += 1;
        }
        let mut month = 0;
        for length in [31, 28 + leap(year) as u32, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
            if left < length {
                break;
            }
            left -= length;
            month += 1;
        }
        let rest = (seconds % 86_400) as u32;
        super::clock([year, month + 1, ((days + 4) % 7) as u32, left + 1, rest / 3600, rest / 60 % 60, rest % 60])
    }
    pub fn your_name() -> Option<String> {
        std::env::var("USER").ok().filter(|name| !name.is_empty() && name != "root")
    }
    pub fn in_explorer_menu() -> bool {
        false
    }
    pub fn set_explorer_menu(_: bool) -> std::io::Result<()> {
        Err(std::io::Error::other("only Windows has this menu"))
    }
}

pub use system::*;
