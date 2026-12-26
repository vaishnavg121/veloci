//! Finds the shells on this computer: Windows PowerShell, PowerShell 7,
//! Command Prompt, every Linux in WSL (such as Ubuntu), Git Bash, the Visual
//! Studio prompts and the servers in your SSH settings. Yours come first.

use std::path::{Path, PathBuf};

use crate::config::{Config, CustomProfile};
use crate::ui::icons;
use crate::ui::kit::Sign;

/// Which kind of shell it is. That decides how Veloci hooks into its prompt.
#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    PowerShell,
    Cmd,
    /// Bash that runs directly, such as Git Bash.
    Bash,
    /// A Linux inside Windows, with its name.
    #[cfg_attr(not(windows), allow(dead_code))]
    Wsl(String),
    Ssh,
    Other,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Profile {
    pub name: String,
    pub kind: Kind,
    pub program: String,
    pub args: Vec<String>,
    pub folder: Option<PathBuf>,
}

impl Profile {
    fn new(name: impl Into<String>, kind: Kind, program: impl Into<String>, args: &[&str]) -> Self {
        let args = args.iter().map(|arg| (*arg).to_owned()).collect();
        Self { name: name.into(), kind, program: program.into(), args, folder: None }
    }

    fn custom(custom: &CustomProfile) -> Option<Self> {
        let mut words = split_command(&custom.command).into_iter();
        let program = words.next()?;
        let kind = kind_of(&program);
        let folder = Some(custom.folder.trim()).filter(|folder| !folder.is_empty()).map(PathBuf::from);
        let name = if custom.name.trim().is_empty() { program.clone() } else { custom.name.clone() };
        Some(Self { name, kind, program, args: words.collect(), folder })
    }

    /// A shell for a command line given to Veloci when it was started.
    pub fn for_command(words: &[String]) -> Option<Self> {
        let (program, args) = words.split_first()?;
        let name = Path::new(program).file_stem()?.to_string_lossy().into_owned();
        Some(Self { name, kind: Kind::Other, program: program.clone(), args: args.to_vec(), folder: None })
    }

    /// Its picture, and the colour of the tile behind it.
    pub fn icon(&self) -> (Sign, u32) {
        match &self.kind {
            Kind::PowerShell | Kind::Cmd if self.name.contains("Developer") => (Sign::Icon(icons::CODE), 0x7a5bb0),
            Kind::PowerShell if self.name.contains('7') => (Sign::Letters(">7"), 0x45598a),
            Kind::PowerShell => (Sign::Letters(">_"), 0x3a72bd),
            Kind::Cmd => (Sign::Letters("C:"), 0x565c66),
            Kind::Wsl(name) => (Sign::Letters("~$"), linux_color(name)),
            Kind::Bash if self.name.contains("Git") => (Sign::Icon(icons::GIT), 0xb9583f),
            Kind::Bash => (Sign::Letters("~$"), 0x3f8f6b),
            Kind::Ssh => (Sign::Icon(icons::REMOTE), 0x2f8a8a),
            Kind::Other => (Sign::Icon(icons::TERMINAL), 0x68707c),
        }
    }

    pub fn can_be_admin(&self) -> bool {
        matches!(self.kind, Kind::PowerShell | Kind::Cmd)
    }
}

fn linux_color(name: &str) -> u32 {
    let name = name.to_lowercase();
    [
        ("ubuntu", 0xd9592b),
        ("debian", 0xb8315a),
        ("kali", 0x3568b8),
        ("arch", 0x2a87bd),
        ("fedora", 0x3c6eb4),
        ("suse", 0x5a9e35),
        ("alpine", 0x2c6486),
    ]
    .iter()
    .find(|(part, _)| name.contains(part))
    .map_or(0x3f8f6b, |(_, color)| *color)
}

/// Goes by the program's file name.
fn kind_of(program: &str) -> Kind {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program).to_lowercase();
    match name.trim_end_matches(".exe") {
        "powershell" | "pwsh" => Kind::PowerShell,
        "cmd" => Kind::Cmd,
        "bash" => Kind::Bash,
        "ssh" => Kind::Ssh,
        _ => Kind::Other,
    }
}

/// Splits a command line at spaces, except inside double quotes.
pub fn split_command(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut started) = (false, false);
    for c in line.trim().chars() {
        match c {
            '"' => (quoted, started) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                }
                started = false;
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

/// Every shell to offer, your own first.
pub fn find(config: &Config) -> Vec<Profile> {
    let mut all: Vec<Profile> = config.profiles.iter().filter_map(Profile::custom).collect();
    all.extend(system());
    all.extend(ssh_hosts());
    let mut seen = Vec::new();
    all.retain(|profile| {
        let new = !seen.contains(&profile.name);
        seen.push(profile.name.clone());
        new
    });
    all
}

/// The shell for a new tab.
pub fn default(profiles: &[Profile], config: &Config) -> usize {
    profiles
        .iter()
        .position(|p| p.name == config.default_profile)
        .or_else(|| profiles.iter().position(|p| !config.hidden_profiles.contains(&p.name)))
        .unwrap_or(0)
}

#[cfg(not(windows))]
fn system() -> Vec<Profile> {
    vec![Profile::new("Bash", Kind::Bash, "bash", &[]), Profile::new("Dash", Kind::Other, "dash", &[])]
}

#[cfg(windows)]
fn system() -> Vec<Profile> {
    let mut found = Vec::new();
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    if let Some(path) = powershell_7() {
        found.push(Profile::new("PowerShell 7", Kind::PowerShell, path, &["-NoLogo"]));
    }
    let powershell = format!(r"{system}\System32\WindowsPowerShell\v1.0\powershell.exe");
    let powershell = if Path::new(&powershell).exists() { powershell } else { "powershell.exe".into() };
    found.push(Profile::new("Windows PowerShell", Kind::PowerShell, powershell, &["-NoLogo"]));
    found.push(Profile::new("Command Prompt", Kind::Cmd, format!(r"{system}\System32\cmd.exe"), &[]));
    let wsl = format!(r"{system}\System32\wsl.exe");
    if Path::new(&wsl).exists() {
        let linuxes = linuxes();
        if linuxes.is_empty() {
            // Runs Microsoft's own installer, which asks before it does anything.
            found.push(Profile::new("Set up Ubuntu", Kind::Other, wsl.clone(), &["--install", "-d", "Ubuntu"]));
        }
        for name in linuxes {
            found.push(Profile::new(name.clone(), Kind::Wsl(name.clone()), wsl.clone(), &["-d", &name]));
        }
    }
    if let Some(path) = git_bash() {
        found.push(Profile::new("Git Bash", Kind::Bash, path, &["--login", "-i"]));
    }
    found.extend(visual_studio());
    found
}

/// The Linux systems in WSL. Windows lists them in the registry, which is much
/// quicker to ask than `wsl --list`.
#[cfg(windows)]
fn linuxes() -> Vec<String> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let Ok(list) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Lxss") else {
        return Vec::new();
    };
    let default: String = list.get_value("DefaultDistribution").unwrap_or_default();
    let mut found: Vec<(bool, String)> = list
        .enum_keys()
        .flatten()
        .filter_map(|id| {
            let name: String = list.open_subkey(&id).ok()?.get_value("DistributionName").ok()?;
            // Docker's own machinery isn't meant to be opened.
            (!name.starts_with("docker-desktop")).then_some((id != default, name))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, name)| name).collect()
}

#[cfg(windows)]
fn powershell_7() -> Option<String> {
    let installed = std::env::var("ProgramFiles").ok().map(|p| PathBuf::from(p).join(r"PowerShell\7\pwsh.exe"));
    let path = installed.filter(|path| path.exists()).or_else(|| on_path("pwsh.exe"))?;
    Some(path.to_string_lossy().into_owned())
}

#[cfg(windows)]
fn on_path(program: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|folder| folder.join(program))
        // `exists` fails on Store apps, whose entries here are special links.
        .find(|path| path.symlink_metadata().is_ok())
}

#[cfg(windows)]
fn git_bash() -> Option<String> {
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
    };
    let installed = [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].into_iter().find_map(|root| {
        RegKey::predef(root).open_subkey(r"SOFTWARE\GitForWindows").ok()?.get_value::<String, _>("InstallPath").ok()
    });
    let path = PathBuf::from(installed.unwrap_or_else(|| r"C:\Program Files\Git".into())).join(r"bin\bash.exe");
    path.exists().then(|| path.to_string_lossy().into_owned())
}

/// The prompts of each Visual Studio, with its compilers ready to use.
#[cfg(windows)]
fn visual_studio() -> Vec<Profile> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let Ok(programs) = std::env::var("ProgramFiles(x86)") else { return Vec::new() };
    let finder = PathBuf::from(programs).join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    if !finder.exists() {
        return Vec::new();
    }
    let ask = |property: &str| {
        let output = std::process::Command::new(&finder)
            .args(["-products", "*", "-utf8", "-property", property])
            .creation_flags(NO_WINDOW)
            .output();
        let text = output.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        text.lines().map(|line| line.trim().to_owned()).filter(|line| !line.is_empty()).collect::<Vec<_>>()
    };
    let (paths, ids, names) = (ask("installationPath"), ask("instanceId"), ask("displayName"));
    let mut found = Vec::new();
    for ((path, id), name) in paths.iter().zip(&ids).zip(&names) {
        let short = name.replace("Visual Studio ", "VS ");
        let batch = format!(r"{path}\Common7\Tools\VsDevCmd.bat");
        if Path::new(&batch).exists() {
            found.push(Profile::new(format!("Developer Prompt, {short}"), Kind::Cmd, "cmd.exe", &["/k", &batch]));
        }
        let module = format!(r"{path}\Common7\Tools\Microsoft.VisualStudio.DevShell.dll");
        if Path::new(&module).exists() {
            let start = format!("Import-Module '{}'; Enter-VsDevShell {id} -SkipAutomaticLocation", module.replace('\'', "''"));
            found.push(Profile::new(
                format!("Developer PowerShell, {short}"),
                Kind::PowerShell,
                "powershell.exe",
                &["-NoLogo", "-NoExit", "-Command", &start],
            ));
        }
    }
    found
}

/// The servers named in `~/.ssh/config`.
fn ssh_hosts() -> Vec<Profile> {
    let Some(home) = std::env::home_dir() else { return Vec::new() };
    let text = std::fs::read_to_string(home.join(".ssh").join("config")).unwrap_or_default();
    hosts_in(&text).into_iter().take(12).map(|host| Profile::new(format!("SSH {host}"), Kind::Ssh, "ssh", &[&host])).collect()
}

fn hosts_in(settings: &str) -> Vec<String> {
    settings
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let (key, hosts) = line.split_once([' ', '\t', '='])?;
            key.eq_ignore_ascii_case("host").then_some(hosts)
        })
        .flat_map(str::split_whitespace)
        // Patterns aren't servers, and a name starting with - would be read as an option.
        .filter(|host| !host.contains(['*', '?', '!', '"']) && !host.starts_with('-'))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines_split_like_in_windows() {
        assert_eq!(
            split_command(r#""C:\Program Files\nu\nu.exe" -c "a b" x"#),
            [r"C:\Program Files\nu\nu.exe", "-c", "a b", "x"]
        );
        assert_eq!(split_command("  python   -i "), ["python", "-i"]);
        assert!(split_command("   ").is_empty());
    }

    #[test]
    fn ssh_servers_without_patterns() {
        let text = "Host pi home-server\n  HostName 10.0.0.2\nHost *\n  User me\nhost=lab\nHost -oProxyCommand=x\n";
        assert_eq!(hosts_in(text), ["pi", "home-server", "lab"]);
    }

    #[test]
    fn own_shells_come_first_and_names_stay_unique() {
        let custom = |name: &str| CustomProfile { name: name.into(), command: "nu".into(), folder: String::new() };
        let config = Config { profiles: vec![custom("Nu"), custom("Nu")], ..Config::default() };
        let found = find(&config);
        assert_eq!(found[0].name, "Nu");
        assert_eq!(found.iter().filter(|p| p.name == "Nu").count(), 1);
    }
}
