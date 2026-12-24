#!/usr/bin/env python3
"""Checks a built calm-pointer.exe: it can reach no network, asks for no rights, and is small.

    python3 scripts/check_exe.py target/release/calm-pointer.exe

Reads the program's own list of the libraries it uses (the import table), with nothing but Python.
"""

import struct
import sys
from pathlib import Path

NETWORK = ("ws2_32", "wsock32", "wininet", "winhttp", "iphlpapi", "dnsapi", "mswsock", "urlmon", "httpapi")
LARGEST = 1_000_000


def imports(data: bytes) -> list[str]:
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    assert data[pe : pe + 4] == b"PE\0\0", "not a Windows program"
    sections, = struct.unpack_from("<H", data, pe + 6)
    optional, = struct.unpack_from("<H", data, pe + 20)
    header = pe + 24
    wide = struct.unpack_from("<H", data, header)[0] == 0x20B
    directories = header + (112 if wide else 96)
    table = []
    for i in range(sections):
        at = header + optional + 40 * i
        size, address, raw_size, raw = struct.unpack_from("<IIII", data, at + 8)
        table.append((address, max(size, raw_size), raw))

    def offset(address: int) -> int:
        for start, size, raw in table:
            if start <= address < start + size:
                return raw + address - start
        raise ValueError(f"address {address:#x} is in no section")

    def name(address: int) -> str:
        at = offset(address)
        return data[at : data.index(b"\0", at)].decode("ascii").lower()

    found = []
    # The ordinary imports (directory 1, 20 bytes each, name at 12) and the delayed ones (13, 32 bytes, name at 4).
    for directory, step, name_at in ((1, 20, 12), (13, 32, 4)):
        address, = struct.unpack_from("<I", data, directories + 8 * directory)
        if not address:
            continue
        at = offset(address)
        while entry := struct.unpack_from("<I", data, at + name_at)[0]:
            found.append(name(entry))
            at += step
    return sorted(set(found))


def main() -> int:
    path = Path(sys.argv[1])
    data = path.read_bytes()
    used = imports(data)
    print(f"{path.name}: {len(data)} bytes, uses {', '.join(used)}")
    problems = [f"uses {dll}, which can reach a network" for dll in used if dll.split(".")[0] in NETWORK]
    if len(data) > LARGEST:
        problems.append(f"larger than {LARGEST} bytes")
    if b'level="asInvoker"' not in data:
        problems.append("its manifest does not say it runs without administrator rights")
    if "CALM_SHOTS".encode("utf-16-le") in data or b"CALM_SHOTS" in data:
        problems.append("this is a build for the checks (test-hooks), not one to release")
    for problem in problems:
        print("FAIL", problem)
    if not problems:
        print("PASS no network library, runs without administrator rights, under 1 MB")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
