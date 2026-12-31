"""An imitated controller with rumble, made through /dev/uinput.

It reports itself as a wired Xbox 360 controller. Every force-feedback request
is answered at once and kept in `log`: ("upload", time, strong, weak, effect),
("play", time, effect, value) or ("erase", time). Times are CLOCK_MONOTONIC
seconds. A client is told apart by its effect number.
"""

import fcntl
import os
import select
import struct
import threading
import time


def _io(number, size=0, direction=0):
    return direction << 30 | size << 16 | ord("U") << 8 | number


EFFECT = 48  # struct ff_effect on a 64-bit kernel
UPLOAD = 8 + 2 * EFFECT  # struct uinput_ff_upload
ERASE = 12  # struct uinput_ff_erase
EV_KEY, EV_ABS, EV_FF, EV_UINPUT = 1, 3, 0x15, 0x101
BUTTONS = {
    "A": 0x130, "B": 0x131, "X": 0x133, "Y": 0x134, "TL": 0x136, "TR": 0x137,
    "SELECT": 0x13A, "START": 0x13B, "MODE": 0x13C, "THUMBL": 0x13D, "THUMBR": 0x13E,
}
STICK, TRIGGER, HAT = (-32768, 32767), (0, 255), (-1, 1)
AXES = {0: STICK, 1: STICK, 2: TRIGGER, 3: STICK, 4: STICK, 5: TRIGGER, 16: HAT, 17: HAT}


class Pad:
    def __init__(self, name=b"Imitated Pad"):
        self.log = []
        self.fd = os.open("/dev/uinput", os.O_RDWR | os.O_NONBLOCK)
        for kind in (0, EV_KEY, EV_ABS, EV_FF):
            fcntl.ioctl(self.fd, _io(100, 4, 1), kind)
        for button in BUTTONS.values():
            fcntl.ioctl(self.fd, _io(101, 4, 1), button)
        for axis in AXES:
            fcntl.ioctl(self.fd, _io(103, 4, 1), axis)
        for effect in (0x50, 0x51, 0x58, 0x59, 0x5A, 0x60):
            fcntl.ioctl(self.fd, _io(107, 4, 1), effect)
        top = [AXES.get(a, (0, 0))[1] for a in range(64)]
        bottom = [AXES.get(a, (0, 0))[0] for a in range(64)]
        ids = struct.pack("80sHHHHI", name, 3, 0x045E, 0x028E, 0x110, 16)
        os.write(self.fd, ids + struct.pack("256i", *top, *bottom, *[0] * 128))
        fcntl.ioctl(self.fd, _io(1))
        self.open = True
        self.server = threading.Thread(target=self._serve, daemon=True)
        self.server.start()

    def button(self, name, down):
        """Press or let go; returns when."""
        report = struct.pack("qqHHi", 0, 0, EV_KEY, BUTTONS[name], int(down))
        os.write(self.fd, report + struct.pack("qqHHi", 0, 0, 0, 0, 0))
        return time.monotonic()

    def _serve(self):
        # On a thread: a client that waits for its answer holds up this
        # program's own calls on the device too.
        while self.open:
            if not select.select([self.fd], [], [], 0.2)[0]:
                continue
            data = os.read(self.fd, 24 * 32)
            for at in range(0, len(data), 24):
                _, _, kind, code, value = struct.unpack_from("qqHHi", data, at)
                self._answer(kind, code, value)

    def _answer(self, kind, code, value):
        now = time.monotonic()
        if kind == EV_UINPUT and code == 1:
            b = bytearray(UPLOAD)
            struct.pack_into("I", b, 0, value & 0xFFFFFFFF)
            fcntl.ioctl(self.fd, _io(200, UPLOAD, 3), b)
            effect = struct.unpack_from("h", b, 10)[0]
            strong, weak = struct.unpack_from("HH", b, 24)
            struct.pack_into("i", b, 4, 0)
            fcntl.ioctl(self.fd, _io(201, UPLOAD, 1), bytes(b))
            self.log.append(("upload", now, strong, weak, effect))
        elif kind == EV_UINPUT and code == 2:
            b = bytearray(ERASE)
            struct.pack_into("I", b, 0, value & 0xFFFFFFFF)
            fcntl.ioctl(self.fd, _io(202, ERASE, 3), b)
            struct.pack_into("i", b, 4, 0)
            fcntl.ioctl(self.fd, _io(203, ERASE, 1), bytes(b))
            self.log.append(("erase", now))
        elif kind == EV_FF:
            self.log.append(("play", now, code, value))

    def close(self):
        time.sleep(0.5)
        self.open = False
        self.server.join()
        fcntl.ioctl(self.fd, _io(2))
        os.close(self.fd)
