#!/usr/bin/env python3
"""Orijinal 'Upgrade Package.exe' icindeki gomulu firmware'i ve meta verileri cikarir.

Kullanim:
    python -I tools/extract_firmware.py "Pusat_K3_Driver/Upgrade Package.exe" cikti_klasoru

Cikti:
    firmware.bin   64 KB SN32F248B flash imaji (RCDATA 4000)
    meta.txt       ISP sifresi, VID/PID, cip adi, derleme zamani, checksum

Not: firmware.bin ureticiye ait; sadece protokol analizi ve acil durum kurtarma icin
yerelde tutulur, depoya eklenmez ve dagitilmaz.
"""
import struct
import sys
from pathlib import Path

RT_RCDATA = 10
META = {
    4007: "isp_password",
    4008: "vid",
    4009: "pid",
    4010: "chip",
    4013: "build_time",
    4014: "checksum",
}


def rsrc_section(d: bytes):
    pe = struct.unpack_from("<I", d, 0x3C)[0]
    nsec = struct.unpack_from("<H", d, pe + 6)[0]
    opt = struct.unpack_from("<H", d, pe + 20)[0]
    for i in range(nsec):
        o = pe + 24 + opt + 40 * i
        if d[o:o + 8].rstrip(b"\0") == b".rsrc":
            _vsize, va, _rsize, raw = struct.unpack_from("<IIII", d, o + 8)
            return va, raw
    raise SystemExit(".rsrc bolumu bulunamadi")


def rcdata(d: bytes):
    va, raw = rsrc_section(d)
    out = {}

    def entries(off):
        n1, n2 = struct.unpack_from("<HH", d, raw + off + 12)
        return [struct.unpack_from("<II", d, raw + off + 16 + 8 * i) for i in range(n1 + n2)]

    for typ, e1 in entries(0):
        if typ != RT_RCDATA or not e1 & 0x80000000:
            continue
        for name, e2 in entries(e1 & 0x7FFFFFFF):
            _lang, e3 = entries(e2 & 0x7FFFFFFF)[0]
            rva, size = struct.unpack_from("<II", d, raw + e3)
            start = rva - va + raw
            out[name] = d[start:start + size]
    return out


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    src, dst = Path(sys.argv[1]), Path(sys.argv[2])
    dst.mkdir(parents=True, exist_ok=True)
    res = rcdata(src.read_bytes())

    fw = res.get(4000)
    if not fw or len(fw) != 0x10000:
        raise SystemExit("RCDATA 4000 (64 KB firmware) bulunamadi")
    sp, reset = struct.unpack_from("<II", fw, 0)
    (dst / "firmware.bin").write_bytes(fw)

    lines = [f"initial_sp=0x{sp:08X}", f"reset_vector=0x{reset:08X}"]
    for rid, key in META.items():
        if rid in res:
            lines.append(f"{key}={res[rid].decode('utf-16le').strip()}")
    (dst / "meta.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    print(f"-> {dst / 'firmware.bin'}")


if __name__ == "__main__":
    main()
