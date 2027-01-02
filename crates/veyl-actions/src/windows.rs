//! Windows programs: one Wine prefix per program, run in bubblewrap.
//!
//! ```text
//! windows/<id>/program.json   not visible in the sandbox
//!              installer/     read-only in the sandbox
//!              prefix/ home/ tmp/
//! windows/.removed/<id>/      removed programs, kept for undo
//! ```

use crate::{
    ActionError, CommandRunner, CommandSpec, Paths, Result, appearance::open_regular, desktop,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs::{self, DirBuilder, File},
    io::{self, Read, Seek, SeekFrom},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    time::Duration,
};
use veyl_proto::{ErrorCode, WindowsInstallArgs};

/// Marks desktop entries written by this module.
pub const DESKTOP_KEY: &str = "X-Veyl-Windows";
const APP_PREFIX: &str = "veyl-win-";
const UNSUPPORTED: &str = "this Windows program may not be supported";
/// Programs Wine must not start. Its PowerShell is a stub that succeeds at
/// everything, so installers asking "is the program still running?" hear yes
/// and wait for the user to close a program that is not open.
const DISABLED: &str = "winemenubuilder.exe,powershell.exe=d";
/// Veyl's Wine (image/Containerfile): a build that runs programs Fedora's does not.
/// Yandex Telemost dies on start with Fedora's. Without it, the Wine in PATH is used.
const VEYL_WINE: &str = "/usr/lib/veyl-wine/wine/bin";
/// DXVK, Direct3D 9 to 11 on Vulkan. Wine's own Direct3D 11 leaves the windows of
/// Chromium and Qt WebEngine programs white.
const DXVK: &str = "/usr/lib/veyl-wine/dxvk";
const DXVK_DLLS: [&str; 4] = ["d3d9", "d3d10core", "d3d11", "dxgi"];
/// DXVK first, Wine's own where the prefix has no DXVK.
const DXVK_OVERRIDES: &str = "d3d9,d3d10core,d3d11,dxgi=n,b";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsProgram {
    pub id: String,
    pub name: String,
    pub entries: Vec<WindowsEntry>,
}

/// One thing the user can start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsEntry {
    pub app_id: String,
    pub name: String,
    /// Path inside the sandbox.
    target: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Installer {
    Exe,
    Msi,
}

impl Installer {
    fn file_name(self) -> &'static str {
        match self {
            Self::Exe => "setup.exe",
            Self::Msi => "setup.msi",
        }
    }
}

/// The program behind an identifier such as `veyl-win-notes-1a2b3c4d.2`.
pub fn program_id(app_id: &str) -> Option<&str> {
    let id = app_id.strip_prefix(APP_PREFIX)?.split('.').next()?;
    is_id(id).then_some(id)
}

fn is_id(id: &str) -> bool {
    (1..=80).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Deletes a half-finished program, also when the installation is cancelled.
struct AreaGuard(Option<PathBuf>);

impl Drop for AreaGuard {
    fn drop(&mut self) {
        if let Some(area) = &self.0 {
            let _ = fs::remove_dir_all(area);
        }
    }
}

/// Copies an installer to where only Veyl can write, so that the file the user
/// agrees to is the file that runs. End with [`release`].
pub async fn stage(paths: &Paths, args: &WindowsInstallArgs) -> Result<WindowsInstallArgs> {
    let source = PathBuf::from(&args.path);
    let file_name = source.file_name().map(ToOwned::to_owned);
    let (true, Some(file_name)) = (source.is_absolute(), file_name) else {
        return Err(ActionError::invalid("the path must be absolute"));
    };
    let folder = staged(paths).join(new_id("setup"));
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)?;
    let mut guard = AreaGuard(Some(folder.clone()));
    let copy = folder.join(file_name);
    let target = copy.clone();
    tokio::task::spawn_blocking(move || {
        let kind = copy_installer(&source, &folder)?;
        Ok::<_, ActionError>(fs::rename(folder.join(kind.file_name()), target)?)
    })
    .await
    .map_err(|error| ActionError::new(ErrorCode::Io, error.to_string()))??;
    let path = copy
        .to_str()
        .ok_or_else(|| ActionError::invalid("the file name is not valid text"))?;
    guard.0 = None;
    Ok(WindowsInstallArgs {
        path: path.to_owned(),
        name: args.name.clone(),
    })
}

/// Deletes a copy made by [`stage`]. Other files are left alone.
pub fn release(paths: &Paths, args: &WindowsInstallArgs) {
    if let Some(folder) = Path::new(&args.path).parent()
        && folder.parent() == Some(&staged(paths))
    {
        let _ = fs::remove_dir_all(folder);
    }
}

/// Deletes copies left behind by a daemon that was killed.
pub fn release_all(paths: &Paths) {
    let _ = fs::remove_dir_all(staged(paths));
}

fn staged(paths: &Paths) -> PathBuf {
    paths.windows().join(".staged")
}

pub async fn install(
    runner: &dyn CommandRunner,
    paths: &Paths,
    args: &WindowsInstallArgs,
) -> Result<WindowsProgram> {
    let source = PathBuf::from(&args.path);
    if !source.is_absolute() || args.path.contains(char::is_control) {
        return Err(ActionError::invalid("the path must be absolute"));
    }
    let mut name = match &args.name {
        Some(name) => name.trim().to_owned(),
        None => clean_name(&source.file_stem().unwrap_or_default().to_string_lossy()),
    };
    if name.is_empty() || name.chars().count() > 100 || name.contains(char::is_control) {
        return Err(ActionError::invalid(
            "the name has 1 to 100 characters on one line",
        ));
    }

    let id = new_id(&name);
    let area = paths.windows().join(&id);
    let mut dir = DirBuilder::new();
    dir.recursive(true).mode(0o700);
    dir.create(&area)?;
    let mut guard = AreaGuard(Some(area.clone()));
    for part in ["installer", "prefix", "home", "tmp"] {
        dir.create(area.join(part))?;
    }
    let installer_dir = area.join("installer");
    let kind = tokio::task::spawn_blocking(move || copy_installer(&source, &installer_dir))
        .await
        .map_err(|error| ActionError::new(ErrorCode::Io, error.to_string()))??;

    // Mono and Gecko would open a dialog here; Wine offers them when needed.
    let init = sandbox(
        paths,
        &area,
        "winemenubuilder.exe,powershell.exe,mscoree,mshtml=d",
    )?
    .args(["wine", "wineboot", "--init"])
    .timeout(Duration::from_secs(300));
    let output = crate::runner::run(runner, init).await?;
    if output.stderr.contains("execvp wine") {
        return Err(ActionError::new(
            ErrorCode::Unsupported,
            "Wine is not installed",
        ));
    }
    output.check("the Windows environment was not created")?;
    settle(runner, paths, &area, 60).await?;
    install_dxvk(&area, Path::new(DXVK));
    let old_links = find_links(&area);
    let old_programs = find_programs(&area);

    let copy = format!("/veyl/installer/{}", kind.file_name());
    let setup = sandbox(paths, &area, DISABLED)?;
    let setup = match kind {
        Installer::Exe => setup.args(["wine", "start", "/wait", "/unix", &copy]),
        Installer::Msi => setup.args(["wine", "msiexec", "/i", &format!("Z:{copy}")]),
    };
    // The user clicks through the installer, so this takes as long as it takes.
    let setup = setup.timeout(Duration::from_secs(4 * 60 * 60));
    let output = crate::runner::run(runner, setup).await?;
    settle(runner, paths, &area, 120).await?;

    let mut targets: Vec<PathBuf> = find_links(&area)
        .difference(&old_links)
        .filter(|link| !is_helper(link))
        .cloned()
        .collect();
    if targets.is_empty() {
        // 3010 (194 as an exit code): done, but Windows would like a restart.
        if !matches!(output.status, Some(0 | 194)) {
            return Err(ActionError::new(
                ErrorCode::Unsupported,
                format!("the installer stopped without finishing; {UNSUPPORTED}"),
            ));
        }
        let programs = find_programs(&area);
        let biggest = programs
            .difference(&old_programs)
            .filter(|program| !is_helper(program))
            .max_by_key(|program| fs::symlink_metadata(program).map_or(0, |m| m.len()));
        targets.extend(biggest.cloned());
    }
    let mut targets: Vec<(String, String)> = targets
        .iter()
        .filter_map(|path| {
            let inside = path.strip_prefix(&area).ok()?.to_str()?;
            let label = clean_name(&path.file_stem()?.to_string_lossy());
            Some((label, format!("/veyl/{inside}")))
        })
        .collect();
    if targets.is_empty() {
        if kind == Installer::Msi {
            return Err(ActionError::new(
                ErrorCode::Unsupported,
                format!("nothing that can be started was installed; {UNSUPPORTED}"),
            ));
        }
        // A program without an installer: the file itself is the program.
        targets.push((name.clone(), copy));
    }
    targets.sort_by_key(|(label, _)| *label != name);
    let mut labels = BTreeSet::new();
    targets.retain(|(label, _)| labels.insert(label.clone()));
    targets.truncate(16);
    if args.name.is_none() && !targets[0].0.is_empty() {
        name.clone_from(&targets[0].0);
    }
    let single = targets.len() == 1;

    let entries = targets.into_iter().enumerate().map(|(i, (label, target))| {
        let suffix = if i == 0 {
            String::new()
        } else {
            format!(".{}", i + 1)
        };
        WindowsEntry {
            app_id: format!("{APP_PREFIX}{id}{suffix}"),
            name: if single || label.is_empty() {
                name.clone()
            } else {
                label
            },
            target,
        }
    });
    let program = WindowsProgram {
        entries: entries.collect(),
        id: id.clone(),
        name,
    };
    let json = serde_json::to_string_pretty(&program).expect("a program always serialises");
    desktop::write_atomic(&area.join("program.json"), &json)?;
    if let Err(error) = write_entries(paths, &program) {
        delete_entries(paths, &program);
        return Err(error);
    }
    guard.0 = None;
    Ok(program)
}

/// Puts DXVK into the prefix, or a newer one over an older. Nothing without DXVK.
fn install_dxvk(area: &Path, from: &Path) {
    let windows = area.join("prefix/drive_c/windows");
    for (arch, folder) in [("x64", "system32"), ("x32", "syswow64")] {
        for dll in DXVK_DLLS {
            let source = from.join(arch).join(format!("{dll}.dll"));
            let target = windows.join(folder).join(format!("{dll}.dll"));
            let Ok(new) = fs::read(&source) else { continue };
            if target.parent().is_some_and(Path::is_dir)
                && fs::read(&target).ok().as_ref() != Some(&new)
            {
                let _ = desktop::write_atomic_bytes(&target, &new);
            }
        }
    }
}

pub async fn launch(runner: &dyn CommandRunner, paths: &Paths, app_id: &str) -> Result<()> {
    let missing = || ActionError::not_found("this Windows program is not installed");
    let area = paths
        .windows()
        .join(program_id(app_id).ok_or_else(missing)?);
    let program = read_program(&area)?;
    let entry = program
        .entries
        .iter()
        .find(|entry| entry.app_id == app_id)
        .ok_or_else(missing)?;
    // Programs installed before the window class was written get it now.
    if !fs::read_to_string(entry_path(paths, entry))
        .is_ok_and(|text| text.contains("StartupWMClass="))
    {
        let _ = write_entries(paths, &program);
    }
    install_dxvk(&area, Path::new(DXVK));
    let cmd =
        sandbox(paths, &area, DISABLED)?.args(["wine", "start", "/wait", "/unix", &entry.target]);
    runner.spawn_detached(cmd).await?;
    Ok(())
}

/// The window class Wine gives the program a start menu entry starts: the name of
/// its file in lower case. A shortcut is read for the file it points to.
fn window_class(area: &Path, target: &str) -> Option<String> {
    let inside = target.strip_prefix("/veyl/prefix/")?;
    let lower = target.to_ascii_lowercase();
    let file = if lower.ends_with(".lnk") {
        let mut bytes = Vec::new();
        File::open(area.join("prefix").join(inside))
            .ok()?
            .take(1 << 20)
            .read_to_end(&mut bytes)
            .ok()?;
        shortcut_target(&bytes)?
    } else {
        target.to_owned()
    };
    let name = file.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
    (name.ends_with(".exe") && name.len() > 4 && !name.contains(char::is_control)).then_some(name)
}

/// The local path a Windows shortcut (.lnk) points to, from its LinkInfo.
fn shortcut_target(bytes: &[u8]) -> Option<String> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if u32_at(0)? != 0x4C {
        return None;
    }
    let flags = u32_at(0x14)?;
    let mut at = 0x4C;
    if flags & 1 != 0 {
        at += 2 + usize::from(u16_at(at)?);
    }
    if flags & 2 == 0 || u32_at(at + 8)? & 1 == 0 {
        return None;
    }
    let start = at + usize::try_from(u32_at(at + 16)?).ok()?;
    let rest = bytes.get(start..)?;
    let end = rest.iter().position(|&b| b == 0)?;
    Some(String::from_utf8_lossy(&rest[..end]).into_owned())
}

/// The folder and the name of an installed Windows program, to watch it run.
pub fn running(paths: &Paths, app_id: &str) -> Option<(PathBuf, String)> {
    let area = paths.windows().join(program_id(app_id)?);
    let program = read_program(&area).ok()?;
    let name = program
        .entries
        .iter()
        .find(|entry| entry.app_id == app_id)
        .map_or(program.name.clone(), |entry| entry.name.clone());
    Some((area, name))
}

/// Takes the program away but keeps its files, so that undo can bring it back.
pub fn remove(paths: &Paths, app_id: &str) -> Result<()> {
    let id = program_id(app_id).ok_or_else(|| ActionError::invalid("not a Windows program"))?;
    set_aside(paths, id).map(drop)
}

pub fn undo_remove(paths: &Paths, app_id: &str) -> Result<()> {
    let id = program_id(app_id).ok_or_else(|| ActionError::invalid("not a Windows program"))?;
    let removed = paths.windows().join(".removed").join(id);
    let area = paths.windows().join(id);
    if area.exists() || !removed.exists() {
        return Err(ActionError::conflict(
            "the program is already back or its files are gone",
        ));
    }
    let program = read_program(&removed)?;
    fs::rename(&removed, &area)?;
    write_entries(paths, &program)
}

/// Undo of an installation: deletes the program with everything it stored.
pub async fn delete(paths: &Paths, id: &str) -> Result<()> {
    if !is_id(id) {
        return Err(ActionError::invalid("not a Windows program"));
    }
    let removed = match set_aside(paths, id) {
        Err(error) if error.code == ErrorCode::NotFound => {
            return Err(ActionError::conflict("the program was already removed"));
        }
        result => result?,
    };
    tokio::task::spawn_blocking(move || fs::remove_dir_all(removed))
        .await
        .map_err(|error| ActionError::new(ErrorCode::Io, error.to_string()))??;
    Ok(())
}

fn set_aside(paths: &Paths, id: &str) -> Result<PathBuf> {
    let area = paths.windows().join(id);
    let program = read_program(&area)?;
    let removed = paths.windows().join(".removed").join(id);
    fs::create_dir_all(paths.windows().join(".removed"))?;
    fs::rename(&area, &removed)?;
    delete_entries(paths, &program);
    Ok(removed)
}

fn read_program(area: &Path) -> Result<WindowsProgram> {
    let json = fs::read(area.join("program.json"))
        .map_err(|_| ActionError::not_found("this Windows program is not installed"))?;
    serde_json::from_slice(&json)
        .map_err(|_| ActionError::new(ErrorCode::Io, "the program's record is damaged"))
}

fn write_entries(paths: &Paths, program: &WindowsProgram) -> Result<()> {
    fs::create_dir_all(paths.applications())?;
    let area = paths.windows().join(&program.id);
    for entry in &program.entries {
        // The dock finds the program of a window by this: Wine names its windows
        // after the file of the program, "program.exe".
        let class = window_class(&area, &entry.target)
            .map(|class| format!("StartupWMClass={class}\n"))
            .unwrap_or_default();
        let text = format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec=/usr/bin/veylctl launch {}\n\
             Icon=wine\n{class}{DESKTOP_KEY}={}\n",
            entry.name.replace('\\', "\\\\"),
            entry.app_id,
            program.id
        );
        desktop::write_atomic(&entry_path(paths, entry), &text)?;
    }
    Ok(())
}

fn delete_entries(paths: &Paths, program: &WindowsProgram) {
    for entry in &program.entries {
        let _ = fs::remove_file(entry_path(paths, entry));
    }
}

fn entry_path(paths: &Paths, entry: &WindowsEntry) -> PathBuf {
    paths
        .applications()
        .join(format!("{}.desktop", entry.app_id))
}

/// Copies first and checks the copy, so nobody can swap the file in between.
fn copy_installer(source: &Path, dir: &Path) -> Result<Installer> {
    let extension = source.extension().unwrap_or_default().to_ascii_lowercase();
    let kind = match extension.to_str() {
        Some("exe") => Installer::Exe,
        Some("msi") => Installer::Msi,
        _ => {
            return Err(ActionError::invalid(
                "only .exe and .msi files can be opened",
            ));
        }
    };
    let mut original = open_regular(source)
        .map_err(|_| ActionError::not_found("the file does not exist or cannot be read"))?;
    let target = dir.join(kind.file_name());
    let mut copy = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&target)?;
    io::copy(&mut original, &mut copy)?;
    let genuine = match kind {
        Installer::Exe => is_pe(&mut copy),
        Installer::Msi => starts_with(&mut copy, 0, b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"),
    };
    if genuine.unwrap_or(false) {
        Ok(kind)
    } else {
        Err(ActionError::invalid("this is not a Windows program"))
    }
}

fn is_pe(file: &mut File) -> io::Result<bool> {
    if !starts_with(file, 0, b"MZ")? {
        return Ok(false);
    }
    let mut offset = [0; 4];
    file.seek(SeekFrom::Start(0x3c))?;
    file.read_exact(&mut offset)?;
    starts_with(file, u32::from_le_bytes(offset).into(), b"PE\0\0")
}

fn starts_with(file: &mut File, offset: u64, magic: &[u8]) -> io::Result<bool> {
    let mut head = vec![0; magic.len()];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut head)?;
    Ok(head == magic)
}

/// Waits until Wine has written its registry. It does so only when the last
/// program ends; a program the installer started may keep running.
async fn settle(
    runner: &dyn CommandRunner,
    paths: &Paths,
    area: &Path,
    seconds: u64,
) -> Result<()> {
    let wait = sandbox(paths, area, DISABLED)?
        .args(["wineserver", "-w"])
        .timeout(Duration::from_secs(seconds));
    match crate::runner::run(runner, wait).await {
        Err(error) if error.code != ErrorCode::Timeout => Err(error),
        _ => Ok(()),
    }
}

/// The start of a command that sees only the system, this program and the
/// screen, sound and graphics card. The caller appends the program to run.
fn sandbox(paths: &Paths, area: &Path, overrides: &str) -> Result<CommandSpec> {
    // Without `--new-session`: the runner has to reach the whole process group,
    // and the daemon has no terminal that could be attacked.
    let mut cmd = CommandSpec::new("bwrap").args([
        "--unshare-user",
        "--unshare-ipc",
        "--unshare-pid",
        "--unshare-uts",
        "--unshare-cgroup-try",
        "--disable-userns",
        "--clearenv",
        "--ro-bind",
        "/usr",
        "/usr",
        "--symlink",
        "usr/bin",
        "/bin",
        "--symlink",
        "usr/lib",
        "/lib",
        "--symlink",
        "usr/lib64",
        "/lib64",
        "--symlink",
        "usr/sbin",
        "/sbin",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--dev-bind-try",
        "/dev/dri",
        "/dev/dri",
    ]);
    // The NVIDIA driver draws through its own devices, not /dev/dri: without them a
    // program has no Vulkan, so no DXVK, and no OpenGL on the graphics card.
    let mut nvidia: Vec<PathBuf> = fs::read_dir("/dev")
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("nvidia"))
        })
        .collect();
    nvidia.sort();
    for device in nvidia {
        cmd = cmd.arg("--dev-bind-try").arg(&device).arg(&device);
    }
    for path in [
        "/sys/dev",
        "/sys/devices",
        "/etc/alternatives",
        "/etc/crypto-policies",
        "/etc/fonts",
        "/etc/glvnd",
        "/etc/hosts",
        "/etc/ld.so.cache",
        "/etc/localtime",
        "/etc/nsswitch.conf",
        "/etc/pki",
        "/etc/resolv.conf",
        "/etc/ssl",
        "/etc/vulkan",
    ] {
        cmd = cmd.args(["--ro-bind-try", path, path]);
    }
    let bind =
        |cmd: CommandSpec, how: &str, from: PathBuf, to: &str| cmd.arg(how).arg(from).arg(to);
    cmd = bind(cmd, "--bind", area.join("tmp"), "/tmp");
    cmd = bind(cmd, "--bind", area.join("prefix"), "/veyl/prefix");
    cmd = bind(cmd, "--bind", area.join("home"), "/veyl/home");
    cmd = bind(cmd, "--ro-bind", area.join("installer"), "/veyl/installer");
    cmd = cmd.args(["--perms", "0700", "--dir", "/run/veyl"]);
    let mut env: Vec<(&str, OsString)> = vec![
        ("PATH", format!("{VEYL_WINE}:/usr/bin").into()),
        ("HOME", "/veyl/home".into()),
        ("USER", "veyl".into()),
        ("LANG", "C.UTF-8".into()),
        ("XDG_RUNTIME_DIR", "/run/veyl".into()),
        ("WINEPREFIX", "/veyl/prefix".into()),
        ("WINEDEBUG", "-all".into()),
        (
            "WINEDLLOVERRIDES",
            format!("{overrides};{DXVK_OVERRIDES}").into(),
        ),
        // Programs built on Qt WebEngine (Chromium) stop drawing pages when its
        // sandbox cannot start, as under Wine. This sandbox is the one that counts.
        ("QTWEBENGINE_DISABLE_SANDBOX", "1".into()),
    ];

    let wayland = wayland_socket(paths);
    let x11 = paths.x_display.as_deref().and_then(x_socket);
    if wayland.is_none() && x11.is_none() {
        return Err(ActionError::new(
            ErrorCode::Unsupported,
            "Windows programs need a graphical session",
        ));
    }
    if let Some(socket) = wayland {
        cmd = bind(cmd, "--ro-bind-try", socket, "/run/veyl/wayland-0");
        env.push(("WAYLAND_DISPLAY", "wayland-0".into()));
    }
    if let Some((display, socket)) = x11 {
        cmd = bind(cmd, "--ro-bind-try", socket.clone().into(), &socket);
        env.push(("DISPLAY", display.into()));
    }
    let sound = paths.runtime_dir.join("pulse/native");
    cmd = bind(cmd, "--ro-bind-try", sound, "/run/veyl/pulse/native");
    env.push(("PULSE_SERVER", "unix:/run/veyl/pulse/native".into()));

    for (key, value) in env {
        cmd = cmd.args(["--setenv", key]).arg(value);
    }
    Ok(cmd.args(["--chdir", "/veyl/home", "--"]))
}

fn wayland_socket(paths: &Paths) -> Option<PathBuf> {
    match &paths.wayland_display {
        // `join` keeps an absolute path as it is, which Wayland allows.
        Some(name) if !name.is_empty() => Some(paths.runtime_dir.join(name)),
        _ => (0..10)
            .map(|n| paths.runtime_dir.join(format!("wayland-{n}")))
            .find(|socket| socket.exists()),
    }
}

/// Splits a local display such as `:0` or `:0.0`.
fn x_socket(display: &str) -> Option<(String, String)> {
    let number = display.strip_prefix(':')?.split('.').next()?;
    let number: u16 = number.parse().ok()?;
    Some((format!(":{number}"), format!("/tmp/.X11-unix/X{number}")))
}

/// Start menu links. The prefix is under the control of the program, so links
/// to other places are never followed.
fn find_links(area: &Path) -> BTreeSet<PathBuf> {
    let drive = area.join("prefix/drive_c");
    let mut found = BTreeSet::new();
    let menu = ["Microsoft", "Windows", "Start Menu"];
    walk(&drive, &["ProgramData"], &menu, "lnk", &mut found);
    for user in subfolders(&drive.join("users")) {
        walk(&user, &["AppData", "Roaming"], &menu, "lnk", &mut found);
    }
    if found.is_empty() {
        walk(
            &drive,
            &["users", "Public"],
            &["Desktop"],
            "lnk",
            &mut found,
        );
    }
    found
}

fn find_programs(area: &Path) -> BTreeSet<PathBuf> {
    let drive = area.join("prefix/drive_c");
    let mut found = BTreeSet::new();
    for folder in ["Program Files", "Program Files (x86)"] {
        walk(&drive, &[folder], &[], "exe", &mut found);
    }
    found
}

fn walk(
    root: &Path,
    first: &[&str],
    second: &[&str],
    extension: &str,
    found: &mut BTreeSet<PathBuf>,
) {
    let mut start = root.to_owned();
    for part in first.iter().chain(second) {
        start.push(part);
        if !fs::symlink_metadata(&start).is_ok_and(|m| m.is_dir()) {
            return;
        }
    }
    let mut folders = vec![(start, 0)];
    let mut budget = 20_000;
    while let Some((folder, depth)) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            budget -= 1;
            if budget == 0 {
                return;
            }
            let path = entry.path();
            // Of the entry itself, not of what a link points to.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth < 6 {
                folders.push((path, depth + 1));
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(extension))
            {
                found.insert(path);
            }
        }
    }
}

fn subfolders(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect()
}

/// Uninstallers, manuals and the like are not worth a launcher entry.
fn is_helper(path: &Path) -> bool {
    const WORDS: [&str; 9] = [
        "unins",
        "удал",
        "readme",
        "help",
        "справка",
        "manual",
        "website",
        "crash",
        "update",
    ];
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let name = name.to_lowercase();
    WORDS.iter().any(|word| name.contains(word))
}

fn clean_name(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(100)
        .collect();
    text.trim().to_owned()
}

fn new_id(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars().take(40) {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = match slug.trim_end_matches('-') {
        "" => "program",
        slug => slug,
    };
    let random = uuid::Uuid::new_v4().simple().to_string();
    format!("{slug}-{}", &random[..8])
}

#[cfg(test)]
mod tests {
    #[test]
    fn dxvk_goes_into_the_prefix_and_a_newer_one_over_it() {
        let dir = tempfile::tempdir().unwrap();
        let (from, area) = (dir.path().join("dxvk"), dir.path().join("area"));
        for arch in ["x64", "x32"] {
            std::fs::create_dir_all(from.join(arch)).unwrap();
            std::fs::write(from.join(arch).join("d3d11.dll"), arch).unwrap();
        }
        let windows = area.join("prefix/drive_c/windows");
        std::fs::create_dir_all(windows.join("system32")).unwrap();
        std::fs::create_dir_all(windows.join("syswow64")).unwrap();
        std::fs::write(windows.join("system32/d3d11.dll"), "wine").unwrap();
        super::install_dxvk(&area, &from);
        assert_eq!(
            std::fs::read_to_string(windows.join("system32/d3d11.dll")).unwrap(),
            "x64"
        );
        assert_eq!(
            std::fs::read_to_string(windows.join("syswow64/d3d11.dll")).unwrap(),
            "x32"
        );
        // No DXVK on this computer: the prefix keeps what it has.
        super::install_dxvk(&area, &dir.path().join("none"));
        assert_eq!(
            std::fs::read_to_string(windows.join("system32/d3d11.dll")).unwrap(),
            "x64"
        );
    }

    #[test]
    fn a_shortcut_names_the_window_class_of_its_program() {
        // Header with HasLinkTargetIDList and HasLinkInfo, an empty ID list, and a
        // LinkInfo with a local base path.
        let mut lnk = vec![0u8; 0x4C];
        lnk[0] = 0x4C;
        lnk[0x14] = 0b11;
        lnk.extend([0, 0]);
        let path = b"C:\\Program Files\\Yandex\\YandexTelemost\\YandexTelemost.exe\0";
        let mut info = vec![0u8; 0x1C];
        info[8] = 1;
        info[16] = 0x1C;
        info.extend_from_slice(path);
        lnk.extend(info);
        let target = super::shortcut_target(&lnk).unwrap();
        assert!(target.ends_with("YandexTelemost.exe"));

        let area = tempfile::tempdir().unwrap();
        let folder = area.path().join("prefix/drive_c/menu");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("T.lnk"), &lnk).unwrap();
        let class = super::window_class(area.path(), "/veyl/prefix/drive_c/menu/T.lnk");
        assert_eq!(class.as_deref(), Some("yandextelemost.exe"));
        assert_eq!(
            super::window_class(area.path(), "/veyl/prefix/drive_c/App.EXE").as_deref(),
            Some("app.exe")
        );
        assert_eq!(
            super::window_class(area.path(), "/veyl/prefix/drive_c/readme.txt"),
            None
        );
    }

    use super::*;
    use crate::{CommandOutput, FakeRunner};

    fn fixture() -> (tempfile::TempDir, Paths, WindowsInstallArgs) {
        let home = tempfile::tempdir().unwrap();
        let mut paths = Paths::new(home.path(), "/run/user/1");
        paths.system_applications.clear();
        paths.x_display = Some(":3.0".into());
        let mut pe = vec![0; 0x44];
        pe[..2].copy_from_slice(b"MZ");
        pe[0x3c] = 0x40;
        pe[0x40..].copy_from_slice(b"PE\0\0");
        let file = home.path().join("Notes Setup.exe");
        fs::write(&file, pe).unwrap();
        let args = WindowsInstallArgs {
            path: file.to_str().unwrap().into(),
            name: Some("Notes".into()),
        };
        (home, paths, args)
    }

    /// An installer that adds a program and an uninstaller to the start menu.
    fn installing(paths: &Paths) -> FakeRunner {
        let runner = FakeRunner::new();
        let windows = paths.windows();
        runner.on("wine start", move |_| {
            let area = subfolders(&windows).remove(0);
            let menu = area.join(
                "prefix/drive_c/users/veyl/AppData/Roaming/Microsoft/Windows/Start Menu/Programs",
            );
            fs::create_dir_all(&menu)?;
            fs::write(menu.join("Notes\nExec=evil.lnk"), "")?;
            fs::write(menu.join("Uninstall Notes.lnk"), "")?;
            Ok(CommandOutput {
                status: Some(0),
                ..Default::default()
            })
        });
        runner
    }

    #[tokio::test]
    async fn sandbox_shows_only_the_program_itself() {
        let (home, paths, args) = fixture();
        let runner = installing(&paths);
        let program = install(&runner, &paths, &args).await.unwrap();
        let area = paths.windows().join(&program.id);
        let own = area.to_str().unwrap();

        let calls = runner.calls();
        let tail = |n: usize| {
            let at = calls[n].iter().position(|arg| arg == "--").unwrap();
            calls[n][at + 1..].join(" ")
        };
        assert_eq!(calls.len(), 4);
        assert_eq!(tail(0), "wine wineboot --init");
        assert_eq!(tail(1), "wineserver -w");
        assert_eq!(tail(2), "wine start /wait /unix /veyl/installer/setup.exe");
        for call in &calls {
            assert_eq!(call[0], "bwrap");
            for flag in ["--clearenv", "--unshare-pid", "--unshare-user"] {
                assert!(call.iter().any(|arg| arg == flag), "{flag}");
            }
            let home = home.path().to_str().unwrap();
            for arg in call.iter().filter(|arg| arg.contains(home)) {
                assert!(arg.starts_with(&format!("{own}/")), "{arg}");
            }
            let line = call.join(" ");
            assert!(line.contains(&format!("--ro-bind {own}/installer /veyl/installer")));
            // Wine's stub answers every question with yes, so installers believe
            // that the program is still running and ask to close it.
            assert!(line.contains("powershell.exe"), "{line}");
            assert!(line.contains(";d3d9,d3d10core,d3d11,dxgi=n,b"), "{line}");
            assert!(
                line.contains("--setenv PATH /usr/lib/veyl-wine/wine/bin:/usr/bin"),
                "{line}"
            );
            assert!(
                line.contains("--setenv QTWEBENGINE_DISABLE_SANDBOX 1"),
                "{line}"
            );
            assert!(!line.contains("veyld.sock") && !line.contains("--ro-bind / /"));
        }

        assert_eq!(program.entries.len(), 1);
        let entry = paths
            .applications()
            .join(format!("veyl-win-{}.desktop", program.id));
        let text = fs::read_to_string(entry).unwrap();
        assert_eq!(text.lines().filter(|l| l.starts_with("Exec=")).count(), 1);

        let app_id = &program.entries[0].app_id;
        desktop::launch(&runner, &paths, app_id).await.unwrap();
        assert!(
            runner.calls()[4]
                .last()
                .unwrap()
                .starts_with("/veyl/prefix/")
        );
    }

    #[tokio::test]
    async fn fake_programs_are_refused_and_leave_nothing() {
        let (home, paths, mut args) = fixture();
        let runner = FakeRunner::new();
        fs::write(
            &args.path,
            "MZ but only text, long enough to look at the header, no PE",
        )
        .unwrap();
        assert!(install(&runner, &paths, &args).await.is_err());
        let msi = home.path().join("a.msi");
        fs::write(&msi, "MZ").unwrap();
        for path in [
            msi.to_str().unwrap(),
            "a.exe",
            "/etc/passwd",
            "/tmp/a\n.exe",
        ] {
            args.path = path.into();
            assert!(install(&runner, &paths, &args).await.is_err(), "{path}");
        }
        args.name = Some("a\nExec=evil".into());
        assert!(install(&runner, &paths, &args).await.is_err());
        assert!(runner.calls().is_empty());
        assert!(subfolders(&paths.windows()).is_empty());
    }

    #[tokio::test]
    async fn remove_keeps_files_and_undo_checks_the_state() {
        let (_home, paths, args) = fixture();
        let program = install(&installing(&paths), &paths, &args).await.unwrap();
        let app_id = &program.entries[0].app_id;
        let save = paths.windows().join(&program.id).join("prefix/save.dat");
        fs::write(&save, "mine").unwrap();

        remove(&paths, app_id).unwrap();
        assert!(desktop::list_apps(&paths).is_empty());
        let error = delete(&paths, &program.id).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::Conflict);
        undo_remove(&paths, app_id).unwrap();
        assert_eq!(fs::read_to_string(&save).unwrap(), "mine");
        assert_eq!(
            undo_remove(&paths, app_id).unwrap_err().code,
            ErrorCode::Conflict
        );

        assert!(delete(&paths, "../../..").await.is_err());
        delete(&paths, &program.id).await.unwrap();
        assert!(!save.exists() && desktop::list_apps(&paths).is_empty());
    }

    #[tokio::test]
    async fn a_file_changed_after_the_question_does_not_run() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::new(home.path(), "/run/user/1");
        let source = home.path().join("setup.msi");
        let genuine = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1 agreed";
        fs::write(&source, genuine).unwrap();
        let args = WindowsInstallArgs {
            path: source.to_str().unwrap().into(),
            name: None,
        };
        let shown = stage(&paths, &args).await.unwrap();
        fs::write(&source, b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1 swapped").unwrap();
        assert_eq!(fs::read(&shown.path).unwrap(), genuine);

        release(&paths, &args);
        assert!(source.exists());
        release(&paths, &shown);
        assert!(!Path::new(&shown.path).exists());
    }
}
