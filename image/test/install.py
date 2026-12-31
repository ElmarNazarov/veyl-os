"""Virtual computer for the installer check, started by image/install-test.sh.

It has two disks: A looks like a Windows disk, B is an empty USB disk of another maker.
install.py check  the whole check: install, compare disk A, start the result
install.py shared install into the free space of disk A, next to Windows, and start the result
install.py vm     create the disks if needed and run the computer until it is powered off
install.py hash   print a checksum of the whole disk A
install.py shot NAME | key a-b c | type TEXT | click X Y    control the running computer
"""
import hashlib
import json
import os
import shutil
import socket
import subprocess
import sys
import time

from screen import save_screen

DISKS = "/disks"
OUT = "/src/output/install"
QMP = "/tmp/install.qmp"
FIRMWARE = "/usr/share/edk2/ovmf"
KEYS = {" ": "spc", "-": "minus", ".": "dot", "/": "slash", "=": "equal", "\n": "ret", ",": "comma",
        ";": "semicolon", "'": "apostrophe"}
SHIFTED = {"_": "minus", "?": "slash", "+": "equal", "(": "9", ")": "0", "{": "bracket_left", "}": "bracket_right", "!": "1", "^": "6", "|": "backslash", ":": "semicolon", ">": "dot", '"': "apostrophe", "*": "8", "&": "7", "$": "4"}


def run(*command, **options):
    subprocess.run(command, check=True, **options)


def make_disks():
    a, b = f"{DISKS}/a.raw", f"{DISKS}/b.raw"
    if not os.path.exists(a):
        shared = os.environ.get("SHARED")
        run("truncate", "-s", "70G" if shared else "6G", a)
        table = ("label: gpt\n"
                 "start=2048, size=100M, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name=\"EFI system partition\"\n"
                 "size=16M, type=E3C9E316-0B5C-4DB8-817D-F92DF00215AE, name=\"Microsoft reserved partition\"\n"
                 f"{'size=6G, ' if shared else ''}type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7, name=\"Basic data partition\"\n")
        run("sfdisk", "-q", a, input=table.encode())
        # One sector per cluster, like Windows: otherwise 100 MB is too small for FAT32.
        run("mkfs.vfat", "-F", "32", "-s", "1", "--offset=2048", a, str(100 * 1024), stdout=subprocess.DEVNULL)
        esp = f"{a}@@{2048 * 512}"
        run("mmd", "-i", esp, "::/EFI", "::/EFI/Microsoft", "::/EFI/Microsoft/Boot", "::/EFI/Boot")
        for target in ("::/EFI/Microsoft/Boot/bootmgfw.efi", "::/EFI/Boot/bootx64.efi"):
            run("mcopy", "-i", esp, f"{FIRMWARE}/EnrollDefaultKeys.efi", target)
        with open(a, "r+b") as disk:
            disk.seek(300 * 1024 * 1024)
            for _ in range(256):
                disk.write(os.urandom(1024 * 1024))
    if not os.path.exists(b):
        run("truncate", "-s", "64G", b)
    if not os.path.exists(f"{DISKS}/vars.qcow2"):
        shutil.copy(f"{FIRMWARE}/OVMF_VARS_4M.secboot.qcow2", f"{DISKS}/vars.qcow2")


def checksum():
    digest = hashlib.sha256()
    with open(f"{DISKS}/a.raw", "rb") as disk:
        while chunk := disk.read(1 << 22):
            digest.update(chunk)
    return digest.hexdigest()


def windows():
    """What must stay the same on a shared disk: three partitions and the files that start Windows."""
    disk = f"{DISKS}/a.raw"
    table = json.loads(subprocess.check_output(["sfdisk", "--json", disk]))["partitiontable"]["partitions"]
    parts = [(p["start"], p["size"], p["type"], p["uuid"]) for p in table[:3]]
    digest = hashlib.sha256()
    with open(disk, "rb") as file:
        for start, size, *_ in parts[1:]:
            file.seek(start * 512)
            for _ in range(0, size * 512, 1 << 20):
                digest.update(file.read(1 << 20))
    for path in ("Microsoft/Boot/bootmgfw.efi",):
        digest.update(subprocess.check_output(["mtype", "-i", f"{disk}@@{2048 * 512}", f"::/EFI/{path}"]))
    return parts, digest.hexdigest()


def vm():
    """Environment: ISO=file in /src/output, KICKSTART=file, SCREEN=gl for a screen with OpenGL."""
    make_disks()
    os.makedirs(OUT, exist_ok=True)
    command = [
        "qemu-system-x86_64", "-machine", "q35,smm=on", "-accel", "kvm", "-cpu", "host",
        "-smp", "6", "-m", "6144", "-vnc", "127.0.0.1:0",
        "-global", "driver=cfi.pflash01,property=secure,value=on",
        "-drive", f"if=pflash,format=qcow2,readonly=on,file={FIRMWARE}/OVMF_CODE_4M.secboot.qcow2",
        "-drive", f"if=pflash,format=qcow2,file={DISKS}/vars.qcow2",
        "-qmp", f"unix:{QMP},server=on,wait=off", "-serial", f"file:{OUT}/serial.log",
        "-device", "qemu-xhci", "-device", "usb-tablet", "-nic", "none",
        "-device", "usb-bot,id=external",
        "-drive", f"if=none,id=b,format=raw,discard=unmap,file={DISKS}/b.raw",
        "-device", "scsi-hd,bus=external.0,scsi-id=0,lun=0,drive=b,vendor=Samsung,product=PSSD T7,serial=B0002,bootindex=2",
        "-drive", f"if=none,id=a,format=raw,file={DISKS}/a.raw",
        "-device", "nvme,drive=a,serial=A0001,bootindex=3",
    ]
    # The plain screen has no driver that niri can use, like a card without its driver.
    command += (["-display", "egl-headless,rendernode=/dev/dri/renderD128", "-vga", "none",
                 "-device", "virtio-vga-gl,xres=1280,yres=800"]
                if os.environ.get("SCREEN") == "gl" else ["-vga", "std"])
    if iso := os.environ.get("ISO"):
        command += ["-drive", f"if=none,id=iso,format=raw,readonly=on,file=/src/output/{iso}",
                    "-device", "usb-storage,drive=iso,removable=on,bootindex=1"]
    if kickstart := os.environ.get("KICKSTART"):
        # Anaconda reads ks.cfg from a volume with this name.
        run("truncate", "-s", "4M", "/tmp/ks.img")
        run("mkfs.vfat", "-n", "OEMDRV", "/tmp/ks.img", stdout=subprocess.DEVNULL)
        run("mcopy", "-i", "/tmp/ks.img", kickstart, "::ks.cfg")
        command += ["-drive", "if=none,id=ks,format=raw,readonly=on,file=/tmp/ks.img",
                    "-device", "usb-storage,drive=ks,removable=on"]
    subprocess.run(command, check=False)


class Monitor:
    def __init__(self):
        self.connection = socket.socket(socket.AF_UNIX)
        self.connection.connect(QMP)
        self.stream = self.connection.makefile("rw")
        self.stream.readline()
        self("qmp_capabilities")

    def __call__(self, name, **arguments):
        self.stream.write(json.dumps({"execute": name, "arguments": arguments}) + "\n")
        self.stream.flush()
        while True:
            reply = json.loads(self.stream.readline())
            if "error" in reply:
                sys.exit(f"{name}: {reply['error']}")
            if "return" in reply:
                return reply["return"]

    def key(self, chord):
        self("send-key", keys=[{"type": "qcode", "data": key} for key in chord.split("-")])
        time.sleep(0.12)

    def text(self, text):
        for letter in text:
            if letter in SHIFTED:
                self.key("shift-" + SHIFTED[letter])
            elif letter.isupper():
                self.key("shift-" + letter.lower())
            else:
                self.key(KEYS.get(letter, letter))

    def click(self, x, y):
        # The screen of the test computer is 1280x800.
        self("input-send-event", events=[
            {"type": "abs", "data": {"axis": axis, "value": int(value * 32767 / size)}}
            for axis, value, size in (("x", x, 1280), ("y", y, 800))])
        for down in (True, False):
            time.sleep(0.1)
            self("input-send-event", events=[{"type": "btn", "data": {"button": "left", "down": down}}])


def start(**environment):
    if os.path.exists(QMP):
        os.remove(QMP)
    computer = subprocess.Popen([sys.executable, __file__, "vm"], env=os.environ | environment)
    while not os.path.exists(QMP):
        time.sleep(0.2)
    time.sleep(0.5)
    return computer, Monitor()


def check():
    """Pictures are for a look afterwards, only the checksum and the time limits can fail."""
    variant = os.environ["VARIANT"]

    def shot(name):
        save_screen(f"{OUT}/{variant}-{name}.png")

    def stop(computer, monitor):
        monitor("system_powerdown")
        computer.wait(90)
        if checksum() != before:
            sys.exit("FAIL: the Windows disk changed")

    make_disks()
    before = checksum()
    computer, monitor = start(ISO=f"veyl-{variant}.iso", KICKSTART="/src/image/test/install.ks")
    time.sleep(150)
    shot("1-installing")
    computer.wait(1200)
    if checksum() != before:
        sys.exit("FAIL: the installer changed the Windows disk")
    print("installed, the Windows disk is unchanged", flush=True)

    # A screen without a driver: text instead of the desktop.
    computer, monitor = start()
    if variant == "nvidia":
        time.sleep(7)
        monitor.key("spc")
        time.sleep(2)
        shot("2-secure-boot")
        for _ in range(3):
            monitor.key("down")
            monitor.key("ret")
            time.sleep(1)
        monitor.text("veyl\n")
        time.sleep(1)
        monitor.key("ret")
    time.sleep(30)
    shot("3-disk-password")
    monitor.text("veyl-disk\n")
    time.sleep(70)
    shot("4-no-driver")
    stop(computer, monitor)

    computer, monitor = start(SCREEN="gl")
    time.sleep(30)
    monitor.text("veyl-disk\n")
    time.sleep(45)
    shot("5-first-start")
    stop(computer, monitor)
    print("started twice, the Windows disk is unchanged")


def check_shared():
    variant = os.environ["VARIANT"]
    make_disks()
    before = windows()
    computer, monitor = start(ISO=f"veyl-{variant}.iso", KICKSTART="/src/image/test/install-shared.ks")
    time.sleep(12)
    # The third line of the start menu opens disks that have Windows.
    monitor.key("down")
    monitor.key("down")
    save_screen(f"{OUT}/{variant}-shared-1-menu.png")
    monitor.key("ret")
    time.sleep(150)
    save_screen(f"{OUT}/{variant}-shared-2-installing.png")
    computer.wait(1200)
    run("sfdisk", "--list", f"{DISKS}/a.raw")
    run("mdir", "-/", "-b", "-i", f"{DISKS}/a.raw@@{2048 * 512}", "::/")
    if windows() != before:
        sys.exit("FAIL: the installer changed Windows")
    print("installed next to Windows, Windows is unchanged", flush=True)

    computer, monitor = start(SCREEN="gl")
    if variant == "nvidia":
        time.sleep(20)  # the blue screen about the key goes away by itself
    time.sleep(30)
    save_screen(f"{OUT}/{variant}-shared-3-disk-password.png")
    monitor.text("veyl-disk\n")
    time.sleep(60)
    save_screen(f"{OUT}/{variant}-shared-4-first-start.png")
    monitor("system_powerdown")
    computer.wait(90)
    if windows() != before:
        sys.exit("FAIL: Veyl changed Windows")
    print("started, Windows is unchanged")


if __name__ == "__main__":
    action, *rest = sys.argv[1:]
    if action == "vm":
        vm()
    elif action == "check":
        check()
    elif action == "shared":
        check_shared()
    elif action == "hash":
        make_disks()
        print(checksum())
    elif action == "shot":
        save_screen(f"{OUT}/{rest[0]}.png")
    elif action == "key":
        monitor = Monitor()
        for chord in rest:
            monitor.key(chord)
    elif action == "type":
        Monitor().text(rest[0])
    elif action == "click":
        Monitor().click(int(rest[0]), int(rest[1]))
    else:
        sys.exit(__doc__)
