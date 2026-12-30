//! May a machine start? All amounts are in MiB.

/// What QEMU itself needs on top of the memory of the guest.
pub const OVERHEAD: u64 = 256;

#[derive(Debug, Clone, Copy)]
pub struct Host {
    pub total: u64,
    /// `MemAvailable` of the kernel.
    pub available: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct Running {
    pub configured: u64,
    /// Already taken by its process, and so already missing in `available`.
    pub resident: u64,
}

/// Memory that always stays with the programs of the user.
pub fn reserve(total: u64) -> u64 {
    (total / 5).max(4096)
}

/// The largest machine that could start on this computer with nothing else open.
pub fn ceiling(total: u64) -> u64 {
    total.saturating_sub(reserve(total) + OVERHEAD)
}

/// The largest machine that may start now, or how much is missing for the
/// smallest one. A guest takes its memory step by step, so what running
/// machines have not touched yet is subtracted here.
fn headroom(host: Host, running: &[Running]) -> i64 {
    let promised: u64 = running
        .iter()
        .map(|vm| (vm.configured + OVERHEAD).saturating_sub(vm.resident))
        .sum();
    host.available as i64 - (promised + reserve(host.total) + OVERHEAD) as i64
}

pub fn startable(host: Host, running: &[Running]) -> u64 {
    headroom(host, running).max(0) as u64
}

/// How much is missing to start a machine with `wanted`; 0 means it may start.
pub fn missing(host: Host, running: &[Running], wanted: u64) -> u64 {
    (wanted as i64 - headroom(host, running)).max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024;

    #[test]
    fn keeps_the_reserve_and_counts_running_machines_once() {
        assert_eq!(reserve(8 * GIB), 4 * GIB);
        assert_eq!(reserve(40 * GIB), 8 * GIB);

        // 32 GiB: the reserve is 6553 MiB.
        let host = |available| Host {
            total: 32 * GIB,
            available,
        };
        assert_eq!(missing(host(20 * GIB), &[], 8 * GIB), 0);
        let limit = 20 * GIB - 6553 - OVERHEAD;
        assert_eq!(startable(host(20 * GIB), &[]), limit);
        assert_eq!(missing(host(20 * GIB), &[], limit + 100), 100);

        // The same machine before and after it has touched its memory.
        let fresh = Running {
            configured: 8 * GIB,
            resident: 0,
        };
        let used = Running {
            configured: 8 * GIB,
            resident: 8 * GIB + OVERHEAD,
        };
        let before = startable(host(24 * GIB), &[fresh]);
        let after = startable(host(16 * GIB - OVERHEAD), &[used]);
        assert_eq!(before, after);

        // Nothing left at all: the amount still says what has to be freed.
        assert_eq!(missing(host(GIB), &[], GIB), 6553 + OVERHEAD);
    }
}
