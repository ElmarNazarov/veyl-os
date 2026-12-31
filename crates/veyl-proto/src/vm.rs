//! Virtual machines. Agents have no access to them.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VmOs {
    Linux,
    /// With UEFI, Secure Boot and TPM 2.0, which its installer requires.
    Windows11,
    /// Old-style BIOS and common devices, for everything else.
    Other,
}

impl VmOs {
    pub const ALL: [Self; 3] = [Self::Linux, Self::Windows11, Self::Other];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Windows11 => "windows11",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VmState {
    Off,
    /// Off, with its memory on disk. The next start continues from there.
    Saved,
    Running,
    Paused,
    ShuttingDown,
    Crashed,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vm {
    pub id: String,
    pub name: String,
    pub os: VmOs,
    pub state: VmState,
    pub memory_mib: u64,
    pub cpus: u32,
    /// The most the disk can grow to.
    pub disk_gib: u64,
    /// What it takes on this computer now, rounded up.
    pub disk_used_gib: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VmCreate {
    pub name: String,
    pub os: VmOs,
    /// Absolute path of the installation image.
    pub iso: String,
    pub memory_mib: u64,
    pub cpus: u32,
    pub disk_gib: u64,
}

/// Suggested and smallest resources of one kind of system on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VmDefaults {
    pub os: VmOs,
    pub memory_mib: u64,
    pub cpus: u32,
    pub disk_gib: u64,
    pub min_memory_mib: u64,
    pub min_cpus: u32,
    pub min_disk_gib: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VmProblemKind {
    /// The processor cannot do it, or the computer's firmware hides it.
    Cpu,
    /// Not an x86 computer, for example a Mac.
    Processor,
    KvmMissing,
    KvmDenied,
    Programs,
    Libvirt,
    Firmware,
    Tpm,
    Disk,
    /// Machines can be created, but not started now.
    Memory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VmProblem {
    pub kind: VmProblemKind,
    /// Plain English. The shell translates by `kind`.
    pub message: String,
    /// The systems that cannot be created because of it.
    pub blocks: Vec<VmOs>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VmHost {
    pub problems: Vec<VmProblem>,
    pub cpus: u32,
    pub memory_mib: u64,
    /// The largest machine that could start now.
    pub startable_mib: u64,
    /// The largest machine that could ever start on this computer.
    pub max_memory_mib: u64,
    pub disk_free_gib: u64,
    pub defaults: Vec<VmDefaults>,
}
