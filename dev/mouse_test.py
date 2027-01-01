"""Runs as root inside the machine of dev/mouse-test.sh. Emulates an MX Master 3S."""

import json
import os
import struct
import subprocess
import threading
import time

LONG, SHORT = 0x11, 0x10
CONTROLS, WIRELESS = 9, 4
RUNTIME = "/run/user/1000"

# Report descriptors: a mouse with buttons and movement and the long report of HID++, and
# the third interface of a receiver with the short and the long one.
MOUSE = bytes.fromhex(
    "0501 0902 A101 8502 0901 A100"
    "0509 1901 2910 1500 2501 9510 7501 8102"
    "0501 1601F8 26FF07 750C 9502 0930 0931 8106 C0 C0"
    "0643FF 0A0202 A101 8511 7508 9513 1500 26FF00 0A0202 8102 0A0202 9102 C0"
)
RECEIVER = bytes.fromhex(
    "0600FF 0901 A101 8510 7508 9506 1500 26FF00 0901 8100 0901 9100 C0"
    "0600FF 0902 A101 8511 7508 9513 1500 26FF00 0902 8100 0902 9100 C0"
)


class Device:
    """The mouse itself, or with `index` a Bolt receiver with the mouse as that number."""

    def __init__(self, index=None):
        self.index = index or 0xFF
        self.behind = index is not None
        self.flags = 0
        self.asked = 0
        self.file = os.open("/dev/uhid", os.O_RDWR | os.O_CLOEXEC)
        about = (3, 0xC548) if self.behind else (5, 0xB034)
        layout = RECEIVER if self.behind else MOUSE
        name = b"USB Receiver" if self.behind else b"MX Master 3S"
        self.write(11, struct.pack("<128s64s64sHHIIII4096s", name, b"", b"", len(layout),
                                   about[0], 0x046D, about[1], 1, 0, layout))
        threading.Thread(target=self.serve, daemon=True).start()

    def write(self, kind, data):
        os.write(self.file, struct.pack("<I", kind) + data)

    def say(self, *data):
        size = 7 if data[0] == SHORT else 20
        self.write(12, struct.pack("<H", size) + bytes(data).ljust(size, b"\0"))

    def event(self, *data):
        self.say(LONG, self.index, *data)

    def remove(self):
        self.write(1, b"")

    def serve(self):
        while True:
            data = os.read(self.file, 4380)
            kind = struct.unpack_from("<I", data)[0]
            if kind == 6:
                self.answer(data[4:24])
            elif kind == 9:
                self.write(10, data[4:8] + struct.pack("<HH", 5, 0))
            elif kind == 13:
                self.write(14, data[4:8] + struct.pack("<H", 0))
                self.answer(data[12:32])

    def answer(self, data):
        report, device, feature, function, *p = data
        if report != LONG:
            return
        if device != self.index:
            self.say(SHORT, device, 0x8F, feature, function, 1 if device == 0xFF else 8)
            return
        known = {0x1B04: (CONTROLS, 0, 5), 0x1D4B: (WIRELESS, 0, 0)}
        controls = [0x50, 0x51, 0x52, 0x53, 0x56, 0xC3, 0xC4]
        call = (feature, function >> 4)
        if call == (0, 0):
            reply = known.get(p[0] << 8 | p[1], (0, 0, 0))
        elif call == (0, 1):
            reply = (4, 5, p[2])
        elif call == (CONTROLS, 0):
            reply = (len(controls),)
        elif call == (CONTROLS, 1):
            reply = (0, controls[p[0]], 0, 0x9C, 0x31, 0, 2, 3, 1)
        elif call == (CONTROLS, 3) and p[:2] == [0, 0xC3]:
            self.asked += 1
            for bit in (0x01, 0x04, 0x10):
                if p[2] & bit << 1:
                    self.flags = self.flags & ~bit | p[2] & bit
            reply = p[:5]
        else:
            self.event(0xFF, feature, function, 2)
            return
        self.event(feature, function, *reply)

    def button(self, held):
        self.event(CONTROLS, 0x00, 0, 0xC3 if held else 0)

    def move(self, x, y):
        self.event(CONTROLS, 0x10, *struct.pack(">hh", x, y))

    def swipe(self, x, y, steps=25):
        """A quick movement of the hand, with 125 reports per second."""
        self.button(True)
        self.move(100, 100)  # the strange first one
        for _ in range(steps):
            self.move(x // steps, y // steps)
            time.sleep(0.008)
        self.button(False)
        time.sleep(1)


def user(*command, **more):
    environment = ["XDG_RUNTIME_DIR=" + RUNTIME, "DBUS_SESSION_BUS_ADDRESS=unix:path=" + RUNTIME + "/bus"]
    for name in os.listdir(RUNTIME):
        if name.startswith("niri.") and name.endswith(".sock"):
            environment.append(f"NIRI_SOCKET={RUNTIME}/{name}")
        if name in ("wayland-1", "wayland-0"):
            environment.append("WAYLAND_DISPLAY=" + name)
    return subprocess.run(["runuser", "-u", "tester", "--", "env", *environment, *command],
                          text=True, capture_output=True, timeout=30, **more)


def niri(what):
    return json.loads(user("niri", "msg", "-j", what).stdout or "null")


def desktop():
    return next(w["idx"] for w in niri("workspaces") if w["is_active"])


def overview():
    return niri("overview-state")["is_open"]


def focused():
    return next((w["id"] for w in niri("windows") if w["is_focused"]), None)


def wait(what, check, seconds=15):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            if check():
                break
        except (TypeError, KeyError, StopIteration, FileNotFoundError):
            pass
        time.sleep(0.1)
    else:
        raise SystemExit(f"FAILED: {what}")
    print("ok:", what)


def service():
    return user("systemctl", "--user", "is-active", "veyl-mouse").stdout.strip()


def idle_wakeups():
    pid = user("systemctl", "--user", "show", "-P", "MainPID", "veyl-mouse").stdout.strip()
    with open(f"/proc/{pid}/status") as status:
        return [line for line in status if "ctxt_switches" in line]


def run():
    subprocess.run(["modprobe", "-a", "uhid", "uinput"], check=True)
    subprocess.run(["systemd-run", "--quiet", "-p", "PAMName=login", "-p", "User=tester",
                    "-p", "TTYPath=/dev/tty1", "-p", "StandardInput=tty", "-p", "StandardOutput=journal",
                    "-E", "XDG_SESSION_TYPE=wayland", "-E", "XDG_SEAT=seat0", "-E", "XDG_VTNR=1",
                    "niri", "--session", "-c", "/usr/share/veyl/niri/config.kdl"], check=True)
    wait("niri runs", lambda: niri("workspaces"), 40)
    user("systemctl", "--user", "start", "veyld", "veyl-mouse")
    wait("without a mouse it waits", lambda: service() == "active")
    assert "Veyl mouse" not in open("/proc/bus/input/devices").read()

    mouse = Device()
    wait("Bluetooth: the button is diverted, for now only", lambda: mouse.flags == 0x11)
    time.sleep(1)
    for _ in range(2):
        before = len(niri("windows"))
        user("niri", "msg", "action", "spawn", "--", "ptyxis", "--new-window")
        wait("a window", lambda: len(niri("windows")) > before)
        user("niri", "msg", "action", "fullscreen-window")
        time.sleep(1)

    record = subprocess.Popen(["libinput", "debug-events", "--enable-tap"], stdout=open("/tmp/seen", "w"))
    time.sleep(1)
    right = focused()
    mouse.swipe(-1500, 100)
    wait("left goes to the program on the left", lambda: focused() not in (right, None))
    mouse.swipe(1500, 100)
    wait("right goes to the program on the right", lambda: focused() == right)
    assert desktop() == 1
    mouse.swipe(100, 1500)
    wait("down goes to the desktop below", lambda: desktop() == 2)
    mouse.swipe(100, -1500)
    wait("up goes to the desktop above", lambda: desktop() == 1)
    mouse.swipe(0, 95, steps=1)  # not a tap, which would be a middle click
    assert desktop() == 1 and not overview()
    mouse.button(True)
    mouse.button(False)
    wait("a press opens the overview", overview)
    mouse.button(True)
    mouse.button(False)
    wait("another one closes it", lambda: not overview())
    record.terminate()
    record.wait()
    events = open("/tmp/seen").read().splitlines()
    seen = {line.split()[1] for line in events if len(line.split()) > 1}
    assert not seen & {"POINTER_MOTION", "POINTER_BUTTON", "GESTURE_PINCH_BEGIN"}, seen

    before = idle_wakeups()
    time.sleep(5)
    assert idle_wakeups() == before, (before, idle_wakeups())
    print("ok: nothing happens while the mouse rests")

    mouse.flags = 0
    mouse.event(WIRELESS, 0, 1, 1, 1)
    wait("diverted again after sleep", lambda: mouse.flags == 0x11)
    mouse.flags = 0
    subprocess.run(["date", "-s", "+1 hour"], stdout=subprocess.DEVNULL, check=True)
    wait("diverted again after the clock jumped, as at resume", lambda: mouse.flags == 0x11)

    def switch(value):
        action = {"type": "settings.set", "args": {"key": "mouse_gestures", "value": value}}
        request = {"v": 1, "id": "1", "method": "actions.execute", "params": {"action": action, "confirmed": True}}
        code = ("import socket,sys; s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]);"
                "s.sendall(sys.argv[2].encode()+b'\\n'); print(s.makefile().readline())")
        answer = user("python3", "-c", code, RUNTIME + "/veyl/veyld.sock", json.dumps(request))
        assert "result" in answer.stdout, answer

    switch(False)
    wait("the setting gives the button back", lambda: mouse.flags == 0 and service() == "inactive")
    switch(True)
    wait("and takes it again", lambda: mouse.flags == 0x11)
    mouse.remove()
    wait("the touchpad goes with the mouse",
         lambda: "Veyl mouse" not in open("/proc/bus/input/devices").read())

    receiver = Device(2)
    # udev cannot see a USB interface here, so the rule for receivers is not tried.
    wait("a receiver", lambda: os.listdir("/sys/class/hidraw"))
    time.sleep(1)
    subprocess.run(["setfacl", "-m", "u:tester:rw", "/dev/" + os.listdir("/sys/class/hidraw")[0]], check=True)
    wait("Bolt: the button is diverted", lambda: receiver.flags == 0x11)
    time.sleep(1)
    receiver.swipe(100, 1500)
    wait("down goes to the desktop below", lambda: desktop() == 2)
    receiver.flags = 0
    receiver.say(SHORT, 2, 0x41, 0x10, 0x62, 0x34, 0xB0)
    receiver.say(SHORT, 2, 0x41, 0x10, 0x22, 0x34, 0xB0)
    wait("diverted again after sleep", lambda: receiver.flags == 0x11)
    user("systemctl", "--user", "stop", "veyl-mouse")
    wait("stopping gives the button back", lambda: receiver.flags == 0)
    print("All passed")


try:
    run()
finally:
    subprocess.run("grep -e SWIPE_BEGIN -e SWIPE_END -A2 /tmp/seen | head -40; journalctl -b --no-pager -o cat _COMM=veyl-mouse | tail -40; journalctl -b --no-pager -o cat _COMM=niri | grep -i libinput; "
                   "journalctl -b --no-pager -p warning -o short-monotonic | tail -25", shell=True)
