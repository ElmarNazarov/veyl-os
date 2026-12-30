"""Boot check, started by image/boot-test.sh inside the veyl-dev container."""
import base64
import json
import os
import socket
import struct
import subprocess
import sys
import time
import zlib

OUT = "/src/output/boot"
KEY = "/tmp/key"
SSH = ["ssh", "-i", KEY, "-p", "2222", "-o", "StrictHostKeyChecking=no",
       "-o", "UserKnownHostsFile=/dev/null", "-o", "LogLevel=ERROR",
       "-o", "ConnectTimeout=5", "root@127.0.0.1"]
AS_TESTER = "runuser -u tester -- env XDG_RUNTIME_DIR=/run/user/$(id -u tester) "


def guest(command):
    done = subprocess.run(SSH + [command], capture_output=True, text=True, timeout=60)
    return done.returncode, (done.stdout + done.stderr).strip()


def wait(what, command, seconds):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if guest(command)[0] == 0:
                return
        except subprocess.TimeoutExpired:
            pass
        time.sleep(2)
    screenshot("timeout")
    sys.exit(f"FAILED: no {what} after {seconds} s, see output/boot/")


def qmp(command, **arguments):
    monitor.write(json.dumps({"execute": command, "arguments": arguments}) + "\n")
    monitor.flush()
    while True:
        reply = json.loads(monitor.readline())
        if "error" in reply:
            sys.exit(f"FAILED: {command}: {reply['error']}")
        if "return" in reply:
            return


def screenshot(name):
    """Save the VM's screen. The monitor's screendump does not work with a GL display, VNC does."""
    with socket.create_connection(("127.0.0.1", 5900), timeout=20) as vnc:
        stream = vnc.makefile("rb")
        vnc.sendall(stream.read(12))
        stream.read(stream.read(1)[0])
        vnc.sendall(b"\x01")
        stream.read(4)
        vnc.sendall(b"\x01")
        width, height = struct.unpack(">HH", stream.read(4))
        stream.read(16)
        stream.read(struct.unpack(">I", stream.read(4))[0])
        vnc.sendall(struct.pack(">BBHHHH", 3, 0, 0, 0, width, height))
        image = bytearray(width * height * 3)
        kind, _, count = struct.unpack(">BBH", stream.read(4))
        assert kind == 0, f"unexpected VNC message {kind}"
        for _ in range(count):
            x, y, w, h, encoding = struct.unpack(">HHHHi", stream.read(12))
            assert encoding == 0, f"unexpected VNC encoding {encoding}"
            for row in range(y, y + h):
                line = stream.read(w * 4)
                rgb = bytearray(w * 3)
                rgb[0::3], rgb[1::3], rgb[2::3] = line[2::4], line[1::4], line[0::4]
                start = (row * width + x) * 3
                image[start:start + w * 3] = rgb

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    rows = b"".join(b"\0" + image[i:i + width * 3] for i in range(0, len(image), width * 3))
    with open(f"{OUT}/{name}.png", "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n"
                + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def type_line(text):
    for key in [{"-": "minus"}.get(c, c) for c in text] + ["ret"]:
        qmp("send-key", keys=[{"type": "qcode", "data": key}])
        time.sleep(0.15)


os.makedirs(OUT, exist_ok=True)
subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", KEY], check=True)
with open(KEY + ".pub", "rb") as f:
    credential = base64.b64encode(f.read()).decode()
vm = subprocess.Popen([
    "bash", "/src/image/test/vm.sh", "/tmp/disk.qcow2",
    "-nic", "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:2222-:22",
    "-vnc", "127.0.0.1:0", "-serial", f"file:{OUT}/serial.log",
    "-qmp", "unix:/tmp/qmp,server=on,wait=off",
    "-smbios", f"type=11,value=io.systemd.credential.binary:ssh.authorized_keys.root={credential}",
])
try:
    time.sleep(2)
    connection = socket.socket(socket.AF_UNIX)
    connection.connect("/tmp/qmp")
    monitor = connection.makefile("rw")
    monitor.readline()
    qmp("qmp_capabilities")

    wait("login screen", "systemctl is-active greetd && pgrep tuigreet", 240)
    time.sleep(4)
    screenshot("login")
    type_line("tester")
    time.sleep(2)
    type_line("veyl-test")
    wait("desktop", AS_TESTER + "systemctl --user is-active graphical-session.target", 60)
    time.sleep(10)
    screenshot("desktop")

    qmp("send-key", keys=[{"type": "qcode", "data": k} for k in ("meta_l", "spc")])
    time.sleep(3)
    screenshot("ask")

    guest("systemctl is-system-running --wait")
    system = guest("systemctl --failed --no-legend --plain")[1]
    user = guest(AS_TESTER + "systemctl --user --failed --no-legend --plain")[1]
    for title, command in [
        ("SELinux", "getenforce"),
        ("bootc status", "bootc status --format humanreadable"),
        ("veylctl status", AS_TESTER + "veylctl status"),
        ("veylctl doctor", AS_TESTER + "veylctl doctor"),
        ("Veyl log", "journalctl -b -q -o cat -n 25 _SYSTEMD_USER_UNIT=veyld.service + _SYSTEMD_USER_UNIT=veyl-shell.service"),
        ("denials", "journalctl -b -q -t audit -g 'avc:.*denied' -n 10 -o cat || true"),
    ]:
        print(f"== {title}\n{guest(command)[1]}")
    print(f"== failed system units\n{system or 'none'}\n== failed user units\n{user or 'none'}")
    if system or user:
        sys.exit("FAILED: there are failed units")
    print("OK: booted, logged in, no failed units. Now look at output/boot/*.png")
finally:
    vm.terminate()
    vm.wait()
