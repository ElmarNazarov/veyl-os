//! Boots a real Linux image through the crate. Needs KVM, libvirt and an image,
//! so it runs only through dev/vm-boot-test.sh.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::time::{Duration, Instant};
use veyl_proto::{ErrorCode, VmCreate, VmOs, VmState};
use veyl_vms::{URI, Vms};
use virt::connect::Connect;
use virt::domain::Domain;

/// The guest's serial line, read until some text appears.
struct Serial(File);

impl Serial {
    fn open(id: &str) -> Self {
        let connection = Connect::open(Some(URI)).unwrap();
        let domain = Domain::lookup_by_uuid_string(&connection, id).unwrap();
        let xml = domain.get_xml_desc(0).unwrap();
        let (_, rest) = xml.split_once("<source path='").unwrap();
        let (path, _) = rest.split_once('\'').unwrap();
        let mut options = File::options();
        options.read(true).write(true).custom_flags(0o4000); // O_NONBLOCK
        Self(options.open(path).unwrap())
    }

    fn wait_for(&mut self, text: &str) -> String {
        let end = Instant::now() + Duration::from_secs(120);
        let mut seen = Vec::new();
        let mut chunk = [0; 4096];
        while Instant::now() < end {
            match self.0.read(&mut chunk) {
                Ok(n) => seen.extend_from_slice(&chunk[..n]),
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
            let so_far = String::from_utf8_lossy(&seen);
            if so_far.contains(text) {
                return so_far.into_owned();
            }
        }
        panic!("no {text:?} in: {}", String::from_utf8_lossy(&seen));
    }

    fn type_line(&mut self, line: &str) {
        self.0.write_all(format!("{line}\n").as_bytes()).unwrap();
    }
}

#[test]
#[ignore = "needs KVM and an image, see dev/vm-boot-test.sh"]
fn a_linux_image_boots_with_its_own_kernel() {
    let iso = std::env::var("VEYL_TEST_ISO").expect("VEYL_TEST_ISO names the image");
    let dir = tempfile::tempdir().unwrap();
    let vms = Vms::new(dir.path().join("machines"));
    let new = VmCreate {
        name: "Test & <Alpine>".into(),
        os: VmOs::Linux,
        iso,
        memory_mib: 512,
        cpus: 1,
        disk_gib: 8,
    };
    let vm = vms.create(&new).unwrap();
    assert_eq!((vm.state, vm.disk_gib), (VmState::Off, 8));
    let again = vms.create(&new).unwrap_err();
    assert_eq!(again.code, ErrorCode::Conflict);

    assert_eq!(vms.start(&vm.id).unwrap().state, VmState::Running);
    let mut serial = Serial::open(&vm.id);
    serial.wait_for("login:");
    serial.type_line("root");
    serial.wait_for("# ");
    serial.type_line("echo kernel=$(uname -r)=");
    let answer = serial.wait_for("-virt=");
    let host = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap();
    println!("host kernel: {}guest answered: {answer}", host);
    assert!(!answer.contains(host.trim()));

    // The network inside, through passt.
    serial.type_line("ip link set eth0 up; udhcpc -q -n -i eth0; echo dhcp=$?=");
    println!("network: {}", serial.wait_for("dhcp=0="));

    // A daemon that starts again finds the machine as it is.
    let restarted = Vms::new(dir.path().join("machines"));
    assert_eq!(restarted.get(&vm.id).unwrap().state, VmState::Running);
    assert_eq!(restarted.pause(&vm.id).unwrap().state, VmState::Paused);
    assert_eq!(restarted.resume(&vm.id).unwrap().state, VmState::Running);
    assert!(restarted.delete(&vm.id, true).is_err());

    // The live image does not listen to the power button by itself.
    serial.type_line("rc-service acpid start; echo acpid=$?=");
    serial.wait_for("acpid=0=");
    // It is started, but it needs a moment before it hears the button.
    std::thread::sleep(Duration::from_secs(3));
    restarted.shutdown(&vm.id).unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    while restarted.get(&vm.id).unwrap().state != VmState::Off {
        assert!(Instant::now() < end, "the machine did not shut down");
        std::thread::sleep(Duration::from_millis(200));
    }

    restarted.start(&vm.id).unwrap();
    assert_eq!(restarted.stop(&vm.id).unwrap().state, VmState::Off);
    assert_eq!(restarted.delete(&vm.id, true).unwrap(), None);
    assert!(!restarted.in_use());
    assert_eq!(vms.list().unwrap(), []);
}
