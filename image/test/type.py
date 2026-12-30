#!/usr/bin/env python3
"""Type the text from stdin into the VM, through its VNC server on 127.0.0.1:5900."""
import socket
import struct
import sys
import time

SHIFTED = '~!@#$%^&*()_+{}|:"<>?'
SHIFT = 0xFFE1

# One line only: a line break in the clipboard must not press Enter.
text = sys.stdin.buffer.read().decode("utf-8-sig").strip()
if not text:
    sys.exit("The clipboard is empty.")
if not all(" " <= c <= "~" for c in text):
    sys.exit("Only one line of Latin letters, digits and signs can be typed.")

vnc = socket.create_connection(("127.0.0.1", 5900))


def read(count: int) -> bytes:
    data = b""
    while len(data) < count:
        part = vnc.recv(count - len(data))
        if not part:
            sys.exit("The VM closed the connection.")
        data += part
    return data


def key(code: int, down: bool) -> None:
    vnc.sendall(struct.pack(">BBxxI", 4, down, code))
    time.sleep(0.008)


read(12)
vnc.sendall(b"RFB 003.008\n")
if 1 not in read(read(1)[0]):
    sys.exit("The VNC server asks for a password.")
vnc.sendall(b"\x01")
read(4)
vnc.sendall(b"\x01")  # shared: the browser stays connected
read(20)
read(struct.unpack(">I", read(4))[0])

for char in text:
    shift = char.isupper() or char in SHIFTED
    if shift:
        key(SHIFT, True)
    key(ord(char), True)
    key(ord(char), False)
    if shift:
        key(SHIFT, False)
time.sleep(0.3)
print(f"Typed {len(text)} characters.")
