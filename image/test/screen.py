"""Take a picture of a test VM."""
import socket
import struct
import zlib


def save_screen(path):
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
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n"
                + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
