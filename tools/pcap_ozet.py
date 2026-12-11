"""USBPcap kaydındaki klavye ayar trafiğini okunur halde döker.

Kullanım:
    py -I tools/pcap_ozet.py captures/07_renk.pcapng [--tum] [--isaret 112233=A,aabbcc=B]

- Host -> klavye SET_REPORT isteklerini (64 bayt veri) ve klavyenin interrupt IN cevaplarını
  zaman sırasıyla yazar.
- Endpoint 1'deki 8 baytlık klavye raporları (tuş vuruşları) varsayılan olarak sadece sayılır;
  --tum ile hepsi yazılır.
- 1.5 sn'den uzun aralıklar ayraç çizgisiyle gösterilir: her "Uygula" bir grup olur.
- Sondaki sıfırlar "(+N x 00)" diye kısaltılır.
"""
import argparse
import subprocess
import sys

TSHARK = r"C:\Program Files\Wireshark\tshark.exe"
FIELDS = [
    "frame.number",
    "frame.time_relative",
    "usb.src",
    "usb.dst",
    "usb.transfer_type",
    "usb.data_len",
    "usbhid.setup.bRequest",
    "usbhid.setup.ReportType",
    "usbhid.setup.ReportID",
    "usbhid.setup.wIndex",
    "usb.data_fragment",
    "usbhid.data",
    "usb.capdata",
]
SET_REPORT = 9
VARSAYILAN_ISARET = {
    "112233": "Renk A",
    "aabbcc": "Renk B",
}


def hex_bicim(h):
    h = h.replace(":", "").lower()
    b = [h[i:i + 2] for i in range(0, len(h), 2)]
    son = len(b)
    while son > 0 and b[son - 1] == "00":
        son -= 1
    govde = " ".join(b[:son]) if son else "00"
    if son < len(b):
        govde += f"  (+{len(b) - son} x 00)"
    return govde, h


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("pcap")
    ap.add_argument("--tum", action="store_true", help="tuş vuruşu raporlarını da yaz")
    ap.add_argument("--isaret", default="", help="hex=etiket,hex=etiket (aranacak bayt dizileri)")
    ap.add_argument("--ara", type=float, default=1.5, help="grup ayracı için saniye")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")

    isaret = dict(VARSAYILAN_ISARET)
    for parca in filter(None, a.isaret.split(",")):
        k, v = parca.split("=", 1)
        isaret[k.lower().replace(" ", "")] = v

    cmd = [TSHARK, "-r", a.pcap, "-T", "fields", "-E", "separator=\t", "-E", "occurrence=f"]
    for f in FIELDS:
        cmd += ["-e", f]
    out = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if out.returncode != 0:
        sys.exit(out.stderr)

    tus_raporu = 0
    son_out = None
    son_t = None
    komut = 0
    for satir in out.stdout.splitlines():
        s = dict(zip(FIELDS, satir.split("\t")))
        veri = s["usb.data_fragment"] or s["usbhid.data"] or s["usb.capdata"]
        t = float(s["frame.time_relative"] or 0)
        src, dst = s["usb.src"], s["usb.dst"]

        breq = s["usbhid.setup.bRequest"]
        if breq and int(breq, 0) == SET_REPORT and dst != "host":
            tur = "OUT SET_REPORT"
            ek = f"tip={s['usbhid.setup.ReportType']} id={s['usbhid.setup.ReportID']} arayuz={s['usbhid.setup.wIndex']}"
            komut += 1
        elif src != "host" and s["usb.transfer_type"] == "0x01" and veri:
            ep = src.rsplit(".", 1)[-1]
            if ep == "1" and len(veri.replace(":", "")) == 16:
                tus_raporu += 1
                if not a.tum:
                    continue
            tur = f"IN  ep{ep}"
            ek = ""
        else:
            continue
        if not veri:
            continue

        govde, ham = hex_bicim(veri)
        if tur.startswith("IN") and ham == son_out:
            print(f"#{s['frame.number']:>5} {t:9.3f} {tur}: aynı paket geri geldi (yankı)")
            son_t = t
            continue
        if tur.startswith("OUT"):
            son_out = ham
        if son_t is not None and t - son_t > a.ara:
            print(f"---------------- {t - son_t:.1f} sn ara ----------------")
        son_t = t
        etiket = [v for k, v in isaret.items() if k in ham]
        isaretler = f"   <== {', '.join(etiket)}" if etiket else ""
        print(f"#{s['frame.number']:>5} {t:9.3f} {tur} {ek}{isaretler}\n        {govde}")

    print(f"\nSET_REPORT: {komut}, atlanan tuş raporu (ep1, 8 bayt): {tus_raporu}")


if __name__ == "__main__":
    main()
