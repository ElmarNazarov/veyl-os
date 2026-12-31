//! Virtual machines of the user.
//!
//! They belong to libvirt's session daemon (`qemu:///session`), which runs as
//! the user, so nothing here needs an administrator. What that mode cannot do:
//! start machines together with the computer, bridge them into the local
//! network, use libvirt's own networks, or hand over PCI devices. Guests reach
//! the network through passt, and nothing reaches them from outside. When the
//! user logs out, the session daemon saves running machines to disk.
//!
//! libvirt is the only source of truth: machines, their settings and states are
//! read from it each time, and Veyl keeps no list of its own. All calls block.

mod host;
mod memory;
mod xml;

use serde_json::json;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use uuid::Uuid;
use veyl_proto::{
    ErrorBody, ErrorCode, Vm, VmCreate, VmHost, VmOs, VmProblem, VmProblemKind, VmState,
};
use virt::connect::Connect;
use virt::domain::Domain;
use virt::error::ErrorNumber;

pub const URI: &str = "qemu:///session";
const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;
const MAX_NAME_CHARS: usize = 64;
const MAX_DISK_GIB: u64 = 8192;
const DISK: &str = "disk.qcow2";

pub type Result<T> = std::result::Result<T, ErrorBody>;

pub struct Vms {
    /// One folder with a disk for each machine.
    folder: PathBuf,
    connection: Mutex<Option<Connect>>,
    /// Held from the look at the memory until libvirt lists the new machine as
    /// running, so that two starts cannot count the same free memory.
    starting: Mutex<()>,
    /// Machines whose window is open.
    viewers: Arc<Mutex<HashSet<String>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn invalid(message: impl Into<String>) -> ErrorBody {
    ErrorBody::new(ErrorCode::InvalidArgument, message)
}

/// With a reason that the shell can translate.
fn refused(code: ErrorCode, reason: &str, message: impl Into<String>) -> ErrorBody {
    ErrorBody::new(code, message).with(json!({"reason": reason}))
}

fn failed(what: &str, error: impl std::fmt::Display) -> ErrorBody {
    ErrorBody::new(ErrorCode::Io, format!("{what}: {error}"))
}

fn from_libvirt(error: virt::error::Error) -> ErrorBody {
    let text = error.message();
    match error.code() {
        ErrorNumber::NoDomain => not_found(),
        ErrorNumber::OperationInvalid => refused(ErrorCode::Conflict, "state", text),
        _ => ErrorBody::new(ErrorCode::Io, text).with(json!({"reason": "libvirt", "text": text})),
    }
}

fn not_found() -> ErrorBody {
    ErrorBody::new(ErrorCode::NotFound, "virtual machine not found")
}

impl Vms {
    pub fn new(folder: PathBuf) -> Self {
        // Otherwise libvirt prints every error to standard error by itself.
        virt::error::clear_error_callback();
        Self {
            folder,
            connection: Mutex::default(),
            starting: Mutex::default(),
            viewers: Arc::default(),
        }
    }

    /// Whether there is any reason to talk to libvirt. Asking it would start it.
    pub fn in_use(&self) -> bool {
        fs::read_dir(&self.folder).is_ok_and(|mut entries| entries.next().is_some())
    }

    /// Opens the connection again if the session daemon was restarted.
    fn connect(&self) -> Result<Connect> {
        let mut kept = lock(&self.connection);
        if let Some(connection) = &*kept
            && connection.is_alive().unwrap_or(false)
        {
            return Ok(connection.clone());
        }
        let connection = Connect::open(Some(URI)).map_err(from_libvirt)?;
        *kept = Some(connection.clone());
        Ok(connection)
    }

    /// Only machines made by Veyl can be reached.
    fn find(&self, id: &str) -> Result<(Domain, VmOs)> {
        let id = Uuid::parse_str(id).map_err(|_| not_found())?;
        let domain = Domain::lookup_by_uuid_string(&self.connect()?, &id.to_string())
            .map_err(from_libvirt)?;
        let os = system(&domain).ok_or_else(not_found)?;
        Ok((domain, os))
    }

    fn disk(&self, id: &str) -> PathBuf {
        self.folder.join(id).join(DISK)
    }

    fn describe(&self, domain: &Domain, os: VmOs) -> std::result::Result<Vm, virt::error::Error> {
        let id = domain.get_uuid_string()?;
        let info = domain.get_info()?;
        let state = match info.state {
            // Blocked means waiting for a device.
            virt_sys::VIR_DOMAIN_RUNNING | virt_sys::VIR_DOMAIN_BLOCKED => VmState::Running,
            virt_sys::VIR_DOMAIN_PAUSED | virt_sys::VIR_DOMAIN_PMSUSPENDED => VmState::Paused,
            virt_sys::VIR_DOMAIN_SHUTDOWN => VmState::ShuttingDown,
            virt_sys::VIR_DOMAIN_SHUTOFF if domain.has_managed_save(0).unwrap_or(false) => {
                VmState::Saved
            }
            virt_sys::VIR_DOMAIN_SHUTOFF => VmState::Off,
            virt_sys::VIR_DOMAIN_CRASHED => VmState::Crashed,
            _ => VmState::Unknown,
        };
        // A lost disk must not hide the machine, so that it can be deleted.
        let disk = self.disk(&id);
        let (size, used) = disk
            .to_str()
            .and_then(|path| domain.get_block_info(path, 0).ok())
            .map_or((0, 0), |info| (info.capacity, info.allocation));
        Ok(Vm {
            id,
            name: domain.get_name()?,
            os,
            state,
            memory_mib: info.max_mem / 1024,
            cpus: info.nr_virt_cpu,
            disk_gib: size / GIB,
            disk_used_gib: used.div_ceil(GIB),
        })
    }

    pub fn list(&self) -> Result<Vec<Vm>> {
        let domains = self.connect()?.list_all_domains(0).map_err(from_libvirt)?;
        let mut vms: Vec<Vm> = domains
            .iter()
            .filter_map(|domain| {
                // One that was deleted meanwhile is left out.
                self.describe(domain, system(domain)?).ok()
            })
            .collect();
        vms.sort_by_cached_key(|vm| (vm.name.to_lowercase(), vm.id.clone()));
        Ok(vms)
    }

    pub fn get(&self, id: &str) -> Result<Vm> {
        let (domain, os) = self.find(id)?;
        self.describe(&domain, os).map_err(from_libvirt)
    }

    /// Looks at the computer and says in plain words what is missing.
    pub fn check(&self) -> Result<VmHost> {
        let host = host::memory()?;
        let disk_free_gib = host::disk_free_gib(&self.folder);
        let mut problems = host::problems(host, disk_free_gib);
        let running = match self.running() {
            Ok(running) => running,
            // Not even installed there.
            Err(_) if host::processor(std::env::consts::ARCH).is_some() => Vec::new(),
            Err(e) => {
                problems.push(VmProblem {
                    kind: VmProblemKind::Libvirt,
                    message: format!("libvirt does not answer: {}", e.message),
                    blocks: VmOs::ALL.into(),
                });
                Vec::new()
            }
        };
        let startable_mib = memory::startable(host, &running);
        let cpus = host::cpus();
        let defaults = host::defaults(host, cpus, disk_free_gib);
        if startable_mib < defaults[0].min_memory_mib
            && !problems.iter().any(|p| p.kind == VmProblemKind::Memory)
        {
            problems.push(VmProblem {
                kind: VmProblemKind::Memory,
                message: "too little memory is free to start a machine now".into(),
                blocks: Vec::new(),
            });
        }
        Ok(VmHost {
            problems,
            cpus,
            memory_mib: host.total,
            startable_mib,
            max_memory_mib: memory::ceiling(host.total),
            disk_free_gib,
            defaults,
        })
    }

    /// Makes the machine, but does not start it.
    pub fn create(&self, new: &VmCreate) -> Result<Vm> {
        let name = new.name.trim();
        if name.is_empty()
            || name.chars().count() > MAX_NAME_CHARS
            || name.starts_with('.')
            || name.contains(|c: char| c == '/' || c.is_control())
        {
            return Err(refused(
                ErrorCode::InvalidArgument,
                "name",
                "the name is empty, too long, starts with a dot or has a slash",
            ));
        }
        let host = self.check()?;
        let limits = host.defaults.iter().find(|d| d.os == new.os);
        let limits = limits.expect("there are defaults for every system");
        if let Some(problem) = host.problems.iter().find(|p| p.blocks.contains(&new.os)) {
            return Err(refused(
                ErrorCode::Unsupported,
                "host",
                problem.message.clone(),
            ));
        }
        if !(limits.min_memory_mib..=host.max_memory_mib).contains(&new.memory_mib) {
            return Err(invalid(format!(
                "the memory must be between {} and {} MiB",
                limits.min_memory_mib, host.max_memory_mib
            )));
        }
        if !(limits.min_cpus..=host.cpus).contains(&new.cpus) {
            return Err(invalid(format!(
                "the number of processors must be between {} and {}",
                limits.min_cpus, host.cpus
            )));
        }
        if !(limits.min_disk_gib..=MAX_DISK_GIB).contains(&new.disk_gib) {
            return Err(invalid(format!(
                "the disk size must be between {} and {MAX_DISK_GIB} GiB",
                limits.min_disk_gib
            )));
        }
        let iso = check_iso(&new.iso)?;

        let connection = self.connect()?;
        if Domain::lookup_by_name(&connection, name).is_ok() {
            return Err(name_taken());
        }
        let id = Uuid::new_v4().to_string();
        let disk = self.disk(&id);
        let disk = disk
            .to_str()
            .ok_or_else(|| invalid("the data folder has an unusual name"))?;
        let own_folder = self.folder.join(&id);
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&own_folder)
            .map_err(|e| failed("cannot create the folder of the machine", e))?;
        let xml = xml::domain(&xml::Machine {
            id: &id,
            name,
            os: new.os,
            iso: &iso,
            disk,
            memory_mib: new.memory_mib,
            cpus: new.cpus,
        });
        let made = create_disk(disk, new.disk_gib).and_then(|()| {
            let domain = Domain::define_xml(&connection, &xml).map_err(|error| {
                // Someone else took the name since the look above.
                if error.code() == ErrorNumber::DomExist {
                    name_taken()
                } else {
                    from_libvirt(error)
                }
            })?;
            self.describe(&domain, new.os).map_err(from_libvirt)
        });
        if made.is_err()
            && let Err(e) = fs::remove_dir_all(&own_folder)
        {
            tracing::warn!("cannot remove {}: {e}", own_folder.display());
        }
        made
    }

    /// All running machines of the session, also those Veyl did not make.
    fn running(&self) -> Result<Vec<memory::Running>> {
        let domains = self
            .connect()?
            .list_all_domains(virt_sys::VIR_CONNECT_LIST_DOMAINS_ACTIVE)
            .map_err(from_libvirt)?;
        let running = domains.iter().filter_map(|domain| {
            let configured = domain.get_info().ok()?.max_mem / 1024;
            let stats = domain.memory_stats(0).unwrap_or_default();
            let resident = stats
                .iter()
                .find(|stat| stat.tag == virt_sys::VIR_DOMAIN_MEMORY_STAT_RSS)
                .map_or(0, |stat| stat.val / 1024);
            Some(memory::Running {
                configured,
                resident,
            })
        });
        Ok(running.collect())
    }

    pub fn start(&self, id: &str) -> Result<Vm> {
        let (domain, os) = self.find(id)?;
        let _starting = lock(&self.starting);
        if domain.is_active().map_err(from_libvirt)? {
            return Err(refused(
                ErrorCode::Conflict,
                "state",
                "the machine is already running",
            ));
        }
        let wanted = domain.get_info().map_err(from_libvirt)?.max_mem / 1024;
        let missing = memory::missing(host::memory()?, &self.running()?, wanted);
        if missing > 0 {
            let text = format!(
                "{missing} MiB of memory are missing. Close programs or stop another machine"
            );
            return Err(ErrorBody::new(ErrorCode::Busy, text)
                .with(json!({"reason": "memory", "missing_mib": missing})));
        }
        domain.create().map_err(from_libvirt)?;
        self.describe(&domain, os).map_err(from_libvirt)
    }

    pub fn pause(&self, id: &str) -> Result<Vm> {
        self.change(id, Domain::suspend)
    }

    pub fn resume(&self, id: &str) -> Result<Vm> {
        self.change(id, Domain::resume)
    }

    /// Presses the power button. The system inside decides what to do.
    pub fn shutdown(&self, id: &str) -> Result<Vm> {
        self.change(id, Domain::shutdown)
    }

    /// Pulls the plug: unsaved work in the machine is lost.
    pub fn stop(&self, id: &str) -> Result<Vm> {
        self.change(id, Domain::destroy)
    }

    fn change<T>(
        &self,
        id: &str,
        change: impl Fn(&Domain) -> std::result::Result<T, virt::error::Error>,
    ) -> Result<Vm> {
        let (domain, os) = self.find(id)?;
        change(&domain).map_err(from_libvirt)?;
        self.describe(&domain, os).map_err(from_libvirt)
    }

    /// Returns the path of the disk if it was kept.
    pub fn delete(&self, id: &str, delete_disk: bool) -> Result<Option<String>> {
        let (domain, _) = self.find(id)?;
        // Not while it starts, or its disk would vanish under it.
        let _starting = lock(&self.starting);
        if domain.is_active().map_err(from_libvirt)? {
            return Err(refused(
                ErrorCode::Conflict,
                "state",
                "stop the machine before deleting it",
            ));
        }
        let id = domain.get_uuid_string().map_err(from_libvirt)?;
        domain
            .undefine_flags(
                virt_sys::VIR_DOMAIN_UNDEFINE_MANAGED_SAVE
                    | virt_sys::VIR_DOMAIN_UNDEFINE_SNAPSHOTS_METADATA
                    | virt_sys::VIR_DOMAIN_UNDEFINE_CHECKPOINTS_METADATA
                    | virt_sys::VIR_DOMAIN_UNDEFINE_NVRAM
                    | virt_sys::VIR_DOMAIN_UNDEFINE_TPM,
            )
            .map_err(from_libvirt)?;
        let folder = self.folder.join(&id);
        if delete_disk {
            return match fs::remove_dir_all(&folder) {
                Err(e) if e.kind() != ErrorKind::NotFound => {
                    Err(failed("the machine is deleted, but its disk is not", e))
                }
                _ => Ok(None),
            };
        }
        let disk = self.disk(&id);
        Ok(disk.exists().then(|| disk.to_string_lossy().into_owned()))
    }

    /// Shows the screen in a window of its own. The machine does not depend on it.
    pub fn open(&self, id: &str) -> Result<()> {
        let (domain, _) = self.find(id)?;
        if !domain.is_active().map_err(from_libvirt)? {
            return Err(refused(
                ErrorCode::Conflict,
                "state",
                "the machine is not running",
            ));
        }
        let id = domain.get_uuid_string().map_err(from_libvirt)?;
        let mut viewers = lock(&self.viewers);
        if viewers.contains(&id) {
            return Ok(());
        }
        quiet_viewer();
        let mut viewer = Command::new("virt-viewer")
            .args(["--connect", URI, "--attach", "--uuid", &id])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| match e.kind() {
                ErrorKind::NotFound => refused(
                    ErrorCode::Unsupported,
                    "viewer",
                    "virt-viewer is not installed",
                ),
                _ => failed("cannot open the screen", e),
            })?;
        // Long enough to see that it cannot reach the desktop at all.
        std::thread::sleep(Duration::from_millis(700));
        if let Ok(Some(status)) = viewer.try_wait() {
            return Err(refused(
                ErrorCode::Io,
                "viewer",
                format!("the window of the machine closed at once ({status})"),
            ));
        }
        viewers.insert(id.clone());
        let open = self.viewers.clone();
        std::thread::spawn(move || {
            let _ = viewer.wait();
            lock(&open).remove(&id);
        });
        Ok(())
    }
}

/// virt-viewer asks on closing whether to end the "session", which sounds as if
/// the machine would stop. Settings the user already has stay untouched.
fn quiet_viewer() {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")));
    let Some(folder) = config.map(|config| config.join("virt-viewer")) else {
        return;
    };
    let written = fs::create_dir_all(&folder)
        .and_then(|()| File::create_new(folder.join("settings")))
        .and_then(|mut file| file.write_all(b"[virt-viewer]\nask-quit=false\n"));
    if let Err(e) = written
        && e.kind() != ErrorKind::AlreadyExists
    {
        tracing::warn!("cannot write the settings of virt-viewer: {e}");
    }
}

fn name_taken() -> ErrorBody {
    refused(
        ErrorCode::Conflict,
        "name_taken",
        "a machine with this name already exists",
    )
}

/// The kind of system Veyl wrote into the machine, `None` for foreign machines.
fn system(domain: &Domain) -> Option<VmOs> {
    let kind = virt_sys::VIR_DOMAIN_METADATA_ELEMENT as i32;
    let element = domain.get_metadata(kind, Some(xml::NAMESPACE), 0).ok()?;
    let (_, rest) = element.split_once('>')?;
    let (value, _) = rest.split_once('<')?;
    VmOs::ALL.into_iter().find(|os| os.as_str() == value)
}

/// Returns the real path of an installation image.
fn check_iso(path: &str) -> Result<String> {
    let bad = |message| refused(ErrorCode::InvalidArgument, "iso", message);
    if !Path::new(path).is_absolute() {
        return Err(bad("the image needs an absolute path"));
    }
    let real = fs::canonicalize(path).map_err(|_| bad("the image cannot be found"))?;
    let text = real
        .to_str()
        .filter(|text| !text.contains(char::is_control))
        .ok_or_else(|| bad("the path of the image has unusual characters"))?;
    // Before opening, which would block on a pipe.
    if !fs::metadata(&real).is_ok_and(|m| m.is_file()) {
        return Err(bad("the image is not a file"));
    }
    // ISO 9660 and UDF discs both say so in their 17th sector.
    let mut mark = [0; 5];
    File::open(&real)
        .and_then(|mut file| {
            file.seek(SeekFrom::Start(16 * 2048 + 1))?;
            file.read_exact(&mut mark)
        })
        .map_err(|_| bad("the image cannot be read"))?;
    if !matches!(&mark, b"CD001" | b"BEA01") {
        return Err(bad("this file is not a disc image"));
    }
    Ok(text.to_owned())
}

/// A thin disk: it takes space only for what the system writes.
fn create_disk(path: &str, gib: u64) -> Result<()> {
    let output = Command::new("qemu-img")
        .args(["create", "-q", "-f", "qcow2", path, &format!("{gib}G")])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| failed("cannot run qemu-img", e))?;
    if output.status.success() {
        return Ok(());
    }
    let reason = String::from_utf8_lossy(&output.stderr);
    Err(failed("cannot create the disk", reason.trim()))
}
