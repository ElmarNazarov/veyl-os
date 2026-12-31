"""Boot check, started by image/boot-test.sh inside the veyl-dev container.

login: sign in as the test user. setup: remove that user and create the first one.
"""
import base64
import json
import os
import socket
import subprocess
import sys
import time

from screen import save_screen

MODE = sys.argv[1]
USER = "elmar" if MODE == "setup" else "tester"
OUT = f"/src/output/boot/{MODE}"
KEY = "/tmp/key"
SSH = ["ssh", "-i", KEY, "-p", "2222", "-o", "StrictHostKeyChecking=no",
       "-o", "UserKnownHostsFile=/dev/null", "-o", "LogLevel=ERROR",
       "-o", "ConnectTimeout=5", "root@127.0.0.1"]
AS_USER = f"runuser -u {USER} -- env XDG_RUNTIME_DIR=/run/user/$(id -u {USER}) "
GREETER = "test -e /run/user/$(id -u greetd)/veyl-greeter/ready"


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
    sys.exit(f"FAILED: no {what} after {seconds} s, see {OUT}/")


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
    save_screen(f"{OUT}/{name}.png")


def press(*keys):
    qmp("send-key", keys=[{"type": "qcode", "data": key} for key in keys])
    time.sleep(0.15)


def type_line(text):
    for key in text:
        press({"-": "minus", "'": "apostrophe"}.get(key, key))
    press("ret")


def set_up():
    """The first start, by keyboard only. The test disk has a user, so it goes first."""
    code, text = guest("systemctl stop greetd && userdel --remove tester && systemctl start greetd")
    if code:
        sys.exit(f"FAILED: the test user was not removed: {text}")
    time.sleep(2)
    wait("setup screen", GREETER, 60)
    time.sleep(3)
    screenshot("setup")
    press("shift", "tab")
    press("right")
    press("tab")
    press("alt", "shift")
    type_line("'kmvfh")  # the same keys give a name in the Russian layout
    press("alt", "shift")
    type_line("")
    type_line("veyl-test")
    type_line("veyl-tset")
    time.sleep(1)
    screenshot("setup-mismatch")
    press("ctrl", "a")
    type_line("veyl-test")
    wait("new user", f"id {USER}", 30)
    time.sleep(3)
    screenshot("setup-done")


def log_in():
    type_line("wrong")
    time.sleep(5)
    screenshot("wrong-password")
    type_line("veyl-test")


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

    wait("login screen", GREETER, 240)
    time.sleep(3)
    screenshot("login")
    if MODE == "setup":
        set_up()
    log_in()
    wait("desktop", AS_USER + "systemctl --user is-active graphical-session.target", 60)
    time.sleep(10)
    screenshot("desktop")

    qmp("send-key", keys=[{"type": "qcode", "data": k} for k in ("meta_l", "spc")])
    time.sleep(3)
    screenshot("ask")

    guest("systemctl is-system-running --wait")
    system = guest("systemctl --failed --no-legend --plain")[1]
    user = guest(AS_USER + "systemctl --user --failed --no-legend --plain")[1]
    for title, command in [
        ("SELinux", "getenforce"),
        ("bootc status", "bootc status --format humanreadable"),
        ("user", f"id {USER}; getent passwd {USER}; ls -Zd /var/home/{USER}; cat /etc/locale.conf; localectl status"),
        ("session", AS_USER + "systemctl --user show-environment | grep -E 'LANG|XKB'"),
        ("login screen log", "journalctl -b -q -o cat -t veyl-greeter -n 40 | grep -v DEBUG"),
        ("veylctl status", AS_USER + "veylctl status"),
        ("veylctl doctor", AS_USER + "veylctl doctor"),
        ("Veyl log", "journalctl -b -q -o cat -n 25 _SYSTEMD_USER_UNIT=veyld.service + _SYSTEMD_USER_UNIT=veyl-shell.service"),
        ("denials", "journalctl -b -q -t audit -g 'avc:.*denied' -n 10 -o cat || true"),
    ]:
        print(f"== {title}\n{guest(command)[1]}")
    print(f"== failed system units\n{system or 'none'}\n== failed user units\n{user or 'none'}")
    if system or user:
        sys.exit("FAILED: there are failed units")
    print(f"OK: booted, logged in, no failed units. Now look at {OUT}/*.png")
finally:
    vm.terminate()
    vm.wait()
