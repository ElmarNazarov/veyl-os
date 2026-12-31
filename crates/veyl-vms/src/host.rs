//! What this computer can do.

use crate::memory::{self, Host};
use rustix::fs::statvfs;
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use veyl_proto::{ErrorBody, ErrorCode, VmDefaults, VmOs, VmProblem, VmProblemKind};

const KVM: &str = "/dev/kvm";
const FIRMWARE: &str = "/usr/share/qemu/firmware";
const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;
/// Below this a new system would soon stop on a full disk.
const MIN_FREE_GIB: u64 = 10;

pub fn memory() -> Result<Host, ErrorBody> {
    let text = fs::read_to_string("/proc/meminfo")
        .map_err(|e| ErrorBody::new(ErrorCode::Io, format!("cannot read the free memory: {e}")))?;
    let field = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name))?;
        let kib: u64 = line.split_whitespace().next()?.parse().ok()?;
        Some(kib / 1024)
    };
    match (field("MemTotal:"), field("MemAvailable:")) {
        (Some(total), Some(available)) => Ok(Host { total, available }),
        _ => Err(ErrorBody::new(ErrorCode::Io, "cannot read the free memory")),
    }
}

pub fn cpus() -> u32 {
    std::thread::available_parallelism().map_or(1, |n| n.get() as u32)
}

/// `folder` may not exist yet.
pub fn disk_free_gib(folder: &Path) -> u64 {
    folder
        .ancestors()
        .find_map(|path| statvfs(path).ok())
        .map_or(0, |fs| fs.f_bavail * fs.f_frsize / GIB)
}

pub fn defaults(host: Host, cpus: u32, disk_free_gib: u64) -> Vec<VmDefaults> {
    let ceiling = memory::ceiling(host.total);
    VmOs::ALL
        .map(|os| {
            let (min_memory, memory, min_cpus, min_disk, disk) = match os {
                VmOs::Linux => (512, (host.total / 4).clamp(2048, 8192), 1, 8, 64),
                // The minimum of Microsoft for Windows 11.
                VmOs::Windows11 => (4096, (host.total / 3).clamp(4096, 16384), 2, 64, 128),
                VmOs::Other => (128, (host.total / 8).clamp(1024, 4096), 1, 1, 32),
            };
            VmDefaults {
                os,
                memory_mib: (memory.min(ceiling) / 512 * 512).max(min_memory),
                cpus: (cpus / 2).clamp(2, 8).min(cpus).max(min_cpus),
                disk_gib: disk.min(disk_free_gib).max(min_disk),
                min_memory_mib: min_memory,
                min_cpus,
                min_disk_gib: min_disk,
            }
        })
        .into()
}

fn problem(kind: VmProblemKind, message: impl Into<String>, blocks: &[VmOs]) -> VmProblem {
    VmProblem {
        kind,
        message: message.into(),
        blocks: blocks.into(),
    }
}

/// Everything that can be seen without libvirt.
pub fn problems(host: Host, disk_free_gib: u64) -> Vec<VmProblem> {
    if let Some(other) = processor(std::env::consts::ARCH) {
        return vec![other]; // Nothing below could change that.
    }
    let mut found = Vec::new();
    found.extend(kvm());

    let missing: Vec<&str> = ["qemu-system-x86_64", "qemu-img", "passt"]
        .into_iter()
        .filter(|name| !installed(name))
        .collect();
    if !missing.is_empty() {
        found.push(problem(
            VmProblemKind::Programs,
            format!("not installed: {}", missing.join(", ")),
            &VmOs::ALL,
        ));
    } else if !installed("virt-viewer") {
        found.push(problem(
            VmProblemKind::Programs,
            "not installed: virt-viewer. Machines run, but their screen cannot be shown",
            &[],
        ));
    }
    if !firmware(false) {
        found.push(problem(
            VmProblemKind::Firmware,
            "the UEFI firmware for virtual machines is not installed",
            &[VmOs::Linux, VmOs::Windows11],
        ));
    } else if !firmware(true) {
        found.push(problem(
            VmProblemKind::Firmware,
            "the firmware with Secure Boot is not installed, Windows 11 needs it",
            &[VmOs::Windows11],
        ));
    }
    if !installed("swtpm") || !installed("swtpm_setup") {
        found.push(problem(
            VmProblemKind::Tpm,
            "the TPM emulator swtpm is not installed, Windows 11 needs it",
            &[VmOs::Windows11],
        ));
    }
    if disk_free_gib < MIN_FREE_GIB {
        found.push(problem(
            VmProblemKind::Disk,
            format!("only {disk_free_gib} GiB of disk space are free, {MIN_FREE_GIB} are needed"),
            &VmOs::ALL,
        ));
    }
    if memory::ceiling(host.total) < 1024 {
        found.push(problem(
            VmProblemKind::Memory,
            "this computer has too little memory for a second system",
            &VmOs::ALL,
        ));
    }
    found
}

/// Hardware virtualization runs only systems for the computer's own processor, and the
/// machines made here are x86 computers.
pub fn processor(arch: &str) -> Option<VmProblem> {
    (arch != "x86_64").then(|| {
        problem(
            VmProblemKind::Processor,
            format!("virtual machines need an x86 processor, and this one is {arch}"),
            &VmOs::ALL,
        )
    })
}

fn kvm() -> Option<VmProblem> {
    let open = File::options().read(true).write(true).open(KVM);
    let (kind, message) = match open.err()?.kind() {
        std::io::ErrorKind::PermissionDenied => (
            VmProblemKind::KvmDenied,
            "this user may not use /dev/kvm".to_owned(),
        ),
        _ => {
            let info = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
            let capable = info
                .lines()
                .filter(|line| line.starts_with("flags"))
                .any(|line| line.split_whitespace().any(|f| f == "vmx" || f == "svm"));
            if capable {
                (
                    VmProblemKind::KvmMissing,
                    "/dev/kvm is missing although the processor supports it".to_owned(),
                )
            } else {
                (
                    VmProblemKind::Cpu,
                    "hardware virtualization is off in the computer's firmware (Intel VT-x, \
                     AMD-V or SVM), or the processor does not have it"
                        .to_owned(),
                )
            }
        }
    };
    Some(problem(kind, message, &VmOs::ALL))
}

fn installed(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            fs::metadata(dir.join(program))
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}

/// Looks through the firmware descriptions that libvirt chooses from.
fn firmware(secure: bool) -> bool {
    fs::read_dir(FIRMWARE)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|file| fs::read(file.path()).ok())
        .filter_map(|text| serde_json::from_slice::<serde_json::Value>(&text).ok())
        .any(|description| {
            let has = |list: &str, name: &str| {
                description[list]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|item| item == name))
            };
            has("interface-types", "uefi")
                && (!secure || has("features", "secure-boot") && has("features", "enrolled-keys"))
        })
}
