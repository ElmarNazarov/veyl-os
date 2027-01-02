//! Watches a running Windows program for the way Wine fails without ending.
//!
//! When the main thread of a program dies (a stack overflow does it), Wine keeps
//! the rest of the process: the kernel shows its leader as a zombie that still
//! has threads, and Wine counts the program as running. Its helpers go on, a
//! window without content may stay, and nothing closes it. The watch ends the
//! whole sandbox then and tells the user.

use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::Duration,
};

const EVERY: Duration = Duration::from_secs(2);

/// Sandboxes watched now, by the folder of their program.
static WATCHED: LazyLock<Mutex<BTreeSet<PathBuf>>> = LazyLock::new(Mutex::default);

/// One process as /proc shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proc {
    pub pid: i32,
    pub ppid: i32,
    /// Only for bubblewrap: its arguments, separated by NUL.
    pub cmdline: Vec<u8>,
    pub comm: String,
    pub zombie: bool,
    pub threads: u32,
}

/// Bubblewrap processes of the sandbox for `area`, and everything below them.
pub fn sandbox(procs: &[Proc], area: &Path) -> (Vec<i32>, Vec<i32>) {
    let marker = [
        b"--bind\0".as_slice(),
        area.join("prefix").as_os_str().as_encoded_bytes(),
        b"\0/veyl/prefix\0",
    ]
    .concat();
    let roots: Vec<i32> = procs
        .iter()
        .filter(|p| p.comm == "bwrap" && contains(&p.cmdline, &marker))
        .map(|p| p.pid)
        .collect();
    let mut children: HashMap<i32, Vec<i32>> = HashMap::new();
    for p in procs {
        children.entry(p.ppid).or_default().push(p.pid);
    }
    // The inner bubblewrap is a child of the outer one: each process once.
    let mut inside = Vec::new();
    let mut todo = roots.clone();
    while let Some(pid) = todo.pop() {
        for &child in children.get(&pid).into_iter().flatten() {
            if !roots.contains(&child) && !inside.contains(&child) {
                inside.push(child);
                todo.push(child);
            }
        }
    }
    (roots, inside)
}

/// A process whose main thread is gone while its other threads run.
pub fn half_dead(procs: &[Proc], inside: &[i32]) -> bool {
    procs
        .iter()
        .any(|p| inside.contains(&p.pid) && p.zombie && p.threads > 1)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn read_procs() -> Vec<Proc> {
    let Ok(dir) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut procs = Vec::new();
    for entry in dir.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<i32>().ok())
        else {
            continue;
        };
        let Ok(status) = fs::read_to_string(entry.path().join("status")) else {
            continue;
        };
        let field = |name: &str| {
            status
                .lines()
                .find_map(|l| l.strip_prefix(name))
                .map(|v| v.trim().to_owned())
                .unwrap_or_default()
        };
        let comm = field("Name:");
        let cmdline = if comm == "bwrap" {
            fs::read(entry.path().join("cmdline")).unwrap_or_default()
        } else {
            Vec::new()
        };
        procs.push(Proc {
            pid,
            ppid: field("PPid:").parse().unwrap_or(0),
            zombie: field("State:").starts_with('Z'),
            threads: field("Threads:").parse().unwrap_or(0),
            cmdline,
            comm,
        });
    }
    procs
}

/// Watches the sandbox of the program in `area` until it ends. A second watch of
/// the same program is not started.
pub fn start(area: PathBuf, name: String, russian: bool) {
    if !WATCHED.lock().expect("never poisoned").insert(area.clone()) {
        return;
    }
    tokio::spawn(async move {
        watch(&area, &name, russian).await;
        WATCHED.lock().expect("never poisoned").remove(&area);
    });
}

async fn watch(area: &Path, name: &str, russian: bool) {
    // The sandbox appears a moment after the launch.
    let mut seen = false;
    let mut suspect = false;
    for round in 0u32.. {
        tokio::time::sleep(EVERY).await;
        let procs = read_procs();
        let (roots, inside) = sandbox(&procs, area);
        if roots.is_empty() {
            if seen || round > 15 {
                return;
            }
            continue;
        }
        seen = true;
        // Twice in a row: a program that ends normally passes through this state
        // for a moment.
        let now = half_dead(&procs, &inside);
        if now && suspect {
            for pid in roots {
                // The inner one is the first process of the sandbox: with it the
                // kernel ends every process inside.
                if let Some(pid) = rustix::process::Pid::from_raw(pid) {
                    let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
                    let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
                }
            }
            tell(name, russian).await;
            return;
        }
        suspect = now;
    }
}

async fn tell(name: &str, russian: bool) {
    let (title, text) = if russian {
        (
            format!("{name} перестала работать"),
            "Программа закрыта вместе со всем, что она запустила.",
        )
    } else {
        (
            format!("{name} stopped working"),
            "It was closed together with everything it started.",
        )
    };
    let _ = tokio::process::Command::new("notify-send")
        .args(["--app-name=Veyl", "--icon=dialog-warning", &title, text])
        .status()
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(pid: i32, ppid: i32, comm: &str) -> Proc {
        Proc {
            pid,
            ppid,
            cmdline: Vec::new(),
            comm: comm.into(),
            zombie: false,
            threads: 1,
        }
    }

    fn bwrap(pid: i32, ppid: i32, area: &str) -> Proc {
        let cmdline =
            format!("bwrap\0--bind\0{area}/prefix\0/veyl/prefix\0--\0wine\0").into_bytes();
        Proc {
            cmdline,
            ..proc(pid, ppid, "bwrap")
        }
    }

    #[test]
    fn finds_the_sandbox_of_one_program_only() {
        let procs = vec![
            bwrap(10, 1, "/w/a"),
            bwrap(11, 10, "/w/a"),
            proc(12, 11, "wineserver"),
            proc(13, 12, "app.exe"),
            bwrap(20, 1, "/w/ab"),
            proc(21, 20, "other.exe"),
        ];
        let (roots, mut inside) = sandbox(&procs, Path::new("/w/a"));
        inside.sort();
        assert_eq!(roots, vec![10, 11]);
        assert_eq!(inside, vec![12, 13]);
    }

    #[test]
    fn a_zombie_with_threads_is_half_dead_a_plain_zombie_is_not() {
        let mut procs = vec![
            bwrap(10, 1, "/w/a"),
            proc(12, 10, "app.exe"),
            proc(13, 10, "helper.exe"),
        ];
        let (_, inside) = sandbox(&procs, Path::new("/w/a"));
        assert!(!half_dead(&procs, &inside));
        procs[2].zombie = true;
        assert!(!half_dead(&procs, &inside));
        procs[1].zombie = true;
        procs[1].threads = 20;
        assert!(half_dead(&procs, &inside));
    }

    #[test]
    fn a_half_dead_process_elsewhere_is_not_this_program() {
        let procs = vec![
            bwrap(10, 1, "/w/a"),
            Proc {
                zombie: true,
                threads: 5,
                ..proc(30, 1, "x")
            },
        ];
        let (_, inside) = sandbox(&procs, Path::new("/w/a"));
        assert!(!half_dead(&procs, &inside));
    }
}
