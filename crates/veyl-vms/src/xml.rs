//! The libvirt description of a new machine.
//!
//! Nothing of the host is shared: no folders, no USB devices, no microphone, and
//! the clipboard and file transfer of SPICE are off. The screen has no network
//! port; the viewer gets it as a file descriptor from libvirt.

use std::fmt::Write;
use veyl_proto::VmOs;

/// Marks machines made by Veyl and holds the kind of system.
pub const NAMESPACE: &str = "https://veyl.org/xmlns/machine/1";

pub struct Machine<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub os: VmOs,
    pub iso: &'a str,
    pub disk: &'a str,
    pub memory_mib: u64,
    pub cpus: u32,
}

/// For text and for attributes. Callers refuse control characters, which XML
/// cannot hold at all.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

pub fn domain(vm: &Machine) -> String {
    let windows = vm.os == VmOs::Windows11;
    // Systems without virtio drivers in their installer get common hardware.
    let (disk_name, disk_bus, network, video) = match vm.os {
        VmOs::Linux => ("vda", "virtio", "virtio", "virtio"),
        VmOs::Windows11 | VmOs::Other => ("sda", "sata", "e1000e", "vga"),
    };
    let os = match vm.os {
        VmOs::Linux => {
            "<os firmware='efi'><type arch='x86_64' machine='q35'>hvm</type>
    <firmware><feature enabled='no' name='secure-boot'/></firmware></os>"
        }
        VmOs::Windows11 => {
            "<os firmware='efi'><type arch='x86_64' machine='q35'>hvm</type>
    <firmware><feature enabled='yes' name='secure-boot'/><feature enabled='yes' name='enrolled-keys'/></firmware></os>"
        }
        VmOs::Other => "<os><type arch='x86_64' machine='q35'>hvm</type></os>",
    };
    let features = if windows {
        "<features><acpi/><apic/><smm state='on'/>
    <hyperv><relaxed state='on'/><vapic state='on'/><spinlocks state='on' retries='8191'/><vpindex state='on'/><synic state='on'/><stimer state='on'/></hyperv></features>"
    } else {
        "<features><acpi/><apic/></features>"
    };
    let clock = if windows {
        "<clock offset='localtime'><timer name='rtc' tickpolicy='catchup'/><timer name='hpet' present='no'/><timer name='hypervclock' present='yes'/></clock>"
    } else {
        "<clock offset='utc'><timer name='rtc' tickpolicy='catchup'/><timer name='hpet' present='no'/></clock>"
    };
    let tpm = if windows {
        "<tpm model='tpm-crb'><backend type='emulator' version='2.0'/></tpm>"
    } else {
        ""
    };
    let mut xml = String::new();
    // The installed system starts first; an empty disk falls through to the
    // image. The image may be gone later without stopping the machine.
    write!(
        xml,
        "<domain type='kvm'>
  <name>{name}</name>
  <uuid>{id}</uuid>
  <metadata><veyl:os xmlns:veyl='{NAMESPACE}'>{kind}</veyl:os></metadata>
  <memory unit='MiB'>{memory}</memory>
  <vcpu>{cpus}</vcpu>
  {os}
  {features}
  <cpu mode='host-passthrough'><topology sockets='1' cores='{cpus}' threads='1'/></cpu>
  {clock}
  <on_poweroff>destroy</on_poweroff><on_reboot>restart</on_reboot><on_crash>destroy</on_crash>
  <pm><suspend-to-mem enabled='no'/><suspend-to-disk enabled='no'/></pm>
  <devices>
    <disk type='file' device='disk'>
      <driver name='qemu' type='qcow2' discard='unmap' error_policy='enospace'/>
      <source file='{disk}'/><target dev='{disk_name}' bus='{disk_bus}'/><boot order='1'/>
    </disk>
    <disk type='file' device='cdrom'>
      <driver name='qemu' type='raw'/>
      <source file='{iso}' startupPolicy='optional'/><target dev='sdb' bus='sata'/><readonly/><boot order='2'/>
    </disk>
    <controller type='usb' model='qemu-xhci'/>
    <interface type='user'><backend type='passt'/><model type='{network}'/></interface>
    <serial type='pty'/><console type='pty'/>
    <channel type='spicevmc'><target type='virtio' name='com.redhat.spice.0'/></channel>
    <input type='tablet' bus='usb'/>
    {tpm}
    <graphics type='spice'><listen type='none'/><clipboard copypaste='no'/><filetransfer enable='no'/></graphics>
    <sound model='ich9'><codec type='output'/></sound>
    <audio id='1' type='spice'/>
    <video><model type='{video}'/></video>
    <memballoon model='virtio'/>
    <rng model='virtio'><backend model='random'>/dev/urandom</backend></rng>
  </devices>
</domain>",
        name = escape(vm.name),
        id = escape(vm.id),
        kind = vm.os.as_str(),
        memory = vm.memory_mib,
        cpus = vm.cpus,
        disk = escape(vm.disk),
        iso = escape(vm.iso),
    )
    .expect("writing to a string cannot fail");
    xml
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_paths_cannot_add_elements() {
        let xml = domain(&Machine {
            id: "0",
            name: "A&B</name><devices>",
            os: VmOs::Linux,
            iso: "/home/u/it's \"new\" <1>.iso",
            disk: "/d",
            memory_mib: 1,
            cpus: 1,
        });
        assert!(xml.contains("<name>A&amp;B&lt;/name&gt;&lt;devices&gt;</name>"));
        assert!(
            xml.contains("<source file='/home/u/it&apos;s &quot;new&quot; &lt;1&gt;.iso' startup")
        );
        assert_eq!(xml.matches("<devices>").count(), 1);
    }
}
