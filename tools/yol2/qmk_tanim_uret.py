"""Pusat K3 Pro için QMK keyboard.json üretir (Yol 2).

Kaynak: fabrika imajındaki tuş tablosu (0xD000, 20 sütun x 7 satır, sütun sütun, 3 bayt).
Fiziksel yerleşim (ISO TR Q, tam boy + üst şerit) aşağıdaki FIZIKSEL tablosunda elle yazılı.

LED sırası stok firmware'le aynı: LED no = satır x 20 + sütun. Yani arayüzün Yol 1'deki LED numaraları
Yol 2'de de geçerli. Izgaranın 140 kanalının hepsi LED olarak tanımlanır; tuşu olmayan kanallar
(yan LED'ler, logo / gösterge adayları) fiziksel konumlarıyla eklenir.

Kullanım (proje kökünden):  py -I tools/yol2/qmk_tanim_uret.py
Çıktı: qmk/keyboards/pusat/k3pro/keyboard.json ve tuş listesi (keymap sırası) ekrana.
"""

import json
import sys
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
IMAJ = KOK / "re" / "firmware" / "firmware.bin"
CIKTI = KOK / "qmk" / "keyboards" / "pusat" / "k3pro" / "keyboard.json"

SATIR, SUTUN = 7, 20

# (satır, sütun): (x, y, genişlik, yükseklik, etiket)  -- birim: tuş (u). ISO TR Q.
# Yer almayanlar: (2,13) ANSI '\' ve (4,12) JIS Ro; fabrika tablosunda var ama ISO kartta tuş yok.
FIZIKSEL = {}


def ekle(r, c, x, y, w=1, h=1, etiket=""):
    FIZIKSEL[(r, c)] = (x, y, w, h, etiket)


# Üst şerit (y = 0)
for i in range(5):
    ekle(6, i, i, 0, etiket=f"G{i + 1}")
ekle(6, 5, 5.25, 0, etiket="Rec")
for i in range(4):
    ekle(6, 15 + i, 11 + i, 0, etiket=f"M{i + 1}")
ekle(6, 19, 15.25, 0, etiket="MR")

# F sırası (y = 1.25)
Y = 1.25
ekle(0, 0, 0, Y, etiket="Esc")
for i, x in enumerate([2, 3, 4, 5, 6.5, 7.5, 8.5, 9.5, 11, 12, 13, 14]):
    ekle(0, 1 + i, x, Y, etiket=f"F{i + 1}")
ekle(0, 14, 15.25, Y, etiket="PrtSc")
ekle(0, 15, 16.25, Y, etiket="ScrLk")
ekle(0, 16, 17.25, Y, etiket="Pause")
ekle(0, 17, 18.5, Y, etiket="Teker modu")
ekle(0, 18, 19.5, Y, etiket="Önceki")
ekle(0, 19, 20.5, Y, etiket="Oynat")
ekle(0, 13, 21.5, Y, etiket="Sonraki")

# Rakam sırası (y = 2.5)
Y = 2.5
ekle(1, 0, 0, Y, etiket='"')
for i in range(10):
    ekle(1, 1 + i, 1 + i, Y, etiket=str((i + 1) % 10))
ekle(1, 11, 11, Y, etiket="*")
ekle(1, 12, 12, Y, etiket="-")
ekle(1, 13, 13, Y, 2, etiket="Bksp")
ekle(1, 14, 15.25, Y, etiket="Ins")
ekle(1, 15, 16.25, Y, etiket="Home")
ekle(1, 16, 17.25, Y, etiket="PgUp")
ekle(1, 17, 18.5, Y, etiket="NumLk")
ekle(1, 18, 19.5, Y, etiket="KP/")
ekle(1, 19, 20.5, Y, etiket="KP*")
ekle(5, 7, 21.5, Y, etiket="KP-")

# Q sırası (y = 3.5)
Y = 3.5
ekle(2, 0, 0, Y, 1.5, etiket="Tab")
for i, e in enumerate("QWERTYUIOP"):
    ekle(2, 1 + i, 1.5 + i, Y, etiket=e)
ekle(2, 11, 11.5, Y, etiket="Ğ")
ekle(2, 12, 12.5, Y, etiket="Ü")
ekle(3, 13, 13.75, Y, 1.25, 2, etiket="Enter")
ekle(2, 14, 15.25, Y, etiket="Del")
ekle(2, 15, 16.25, Y, etiket="End")
ekle(2, 16, 17.25, Y, etiket="PgDn")
ekle(2, 17, 18.5, Y, etiket="KP7")
ekle(2, 18, 19.5, Y, etiket="KP8")
ekle(2, 19, 20.5, Y, etiket="KP9")
ekle(5, 10, 21.5, Y, 1, 2, etiket="KP+")

# A sırası (y = 4.5)
Y = 4.5
ekle(3, 0, 0, Y, 1.75, etiket="Caps")
for i, e in enumerate("ASDFGHJKL"):
    ekle(3, 1 + i, 1.75 + i, Y, etiket=e)
ekle(3, 10, 10.75, Y, etiket="Ş")
ekle(3, 11, 11.75, Y, etiket="İ")
ekle(3, 12, 12.75, Y, etiket=",")
ekle(3, 17, 18.5, Y, etiket="KP4")
ekle(3, 18, 19.5, Y, etiket="KP5")
ekle(3, 19, 20.5, Y, etiket="KP6")

# Z sırası (y = 5.5)
Y = 5.5
ekle(4, 0, 0, Y, 1.25, etiket="LShift")
ekle(4, 1, 1.25, Y, etiket="<")
for i, e in enumerate("ZXCVBNM"):
    ekle(4, 2 + i, 2.25 + i, Y, etiket=e)
ekle(4, 9, 9.25, Y, etiket="Ö")
ekle(4, 10, 10.25, Y, etiket="Ç")
ekle(4, 11, 11.25, Y, etiket=".")
ekle(4, 13, 12.25, Y, 2.75, etiket="RShift")
ekle(4, 15, 16.25, Y, etiket="Up")
ekle(4, 17, 18.5, Y, etiket="KP1")
ekle(4, 18, 19.5, Y, etiket="KP2")
ekle(4, 19, 20.5, Y, etiket="KP3")
ekle(5, 9, 21.5, Y, 1, 2, etiket="KPEnt")

# Alt sıra (y = 6.5)
Y = 6.5
ekle(5, 0, 0, Y, 1.25, etiket="LCtrl")
ekle(5, 1, 1.25, Y, 1.25, etiket="LWin")
ekle(5, 2, 2.5, Y, 1.25, etiket="LAlt")
ekle(5, 3, 3.75, Y, 6.25, etiket="Space")
ekle(5, 4, 10, Y, 1.25, etiket="AltGr")
ekle(5, 5, 11.25, Y, 1.25, etiket="FN")
ekle(5, 6, 12.5, Y, 1.25, etiket="Menu")
ekle(5, 8, 13.75, Y, 1.25, etiket="RCtrl")
ekle(5, 14, 15.25, Y, etiket="Left")
ekle(5, 15, 16.25, Y, etiket="Down")
ekle(5, 16, 17.25, Y, etiket="Right")
ekle(5, 18, 18.5, Y, 2, etiket="KP0")
ekle(5, 19, 20.5, Y, etiket="KP.")

# Tuşu olmayan LED kanalları.
# Yan LED'ler: stok firmware çiftler halinde sürüyor (aynı renk): (sol, sağ).
YAN_CIFTLER = [(126, 133), (127, 134), (128, 74), (129, 75), (130, 76), (131, 94), (132, 96)]
# Yan şeritler ışık yolu (canlı mod testiyle bulundu): 7 LED tek saydam parçayı aydınlatıyor, üstte
# 3 kısa çizgi + 1 çubuk, yan yüzde 10 pencere; renkler içeride karışıp geçiş yapıyor. Sağda arkadan öne
# 133 -> 134 -> 74 -> 75 -> 76 -> 94 -> 96 doğrulandı; solda 126 en arkada, 130-132 en önde. Çift 0 = en arka.
# y: çizgiler sayı sırası üstü / sayı-Tab arası / Tab ortası; çubuk Caps üstü - Shift altı.
YAN_Y = [2.7, 3.25, 3.85, 4.6, 5.1, 5.6, 6.1]
# Boş kanallar (beyaz yakınca hiçbir yer yanmıyor): 53 (ANSI '\' yeri), 92 (JIS yeri),
# 111-113, 117 (LED takılmamış). İndeks = satır x 20 + sütun kalsın diye yerleşimde duruyorlar.
# NUM / CAP / SCR / WIN göstergeleri matriste değil, ayrı pinlerde (GOSTERGELER).
BILINMEYEN = {53: (13.5, 3.5), 92: (12.25, 5.5), 111: (17.5, 0), 112: (18.5, 0), 113: (19.5, 0), 117: (20.5, 0)}
# Göstergeler: stok 0x5090, bilgisayarın LED baytına göre B13 / B14 / B15 (ve Win kilidi B12, k3pro.c'de).
# Aktif LOW (0x2b6c = BCLR yakar, 0x2f0c = BSET söndürür), push-pull çıkış (0x2bc4 ile MODE = 1).
GOSTERGELER = {"num_lock": "B13", "caps_lock": "B14", "scroll_lock": "B15", "on_state": 0}

GENISLIK_U = 22.5  # en sağ tuşun sağ kenarı
YUKSEKLIK_U = 7.5


def qmk_x(xc):
    return max(0, min(224, round(xc / GENISLIK_U * 224)))


def qmk_y(yc):
    return max(0, min(64, round(yc / YUKSEKLIK_U * 64)))


KATMANLAR = KOK / "qmk" / "keyboards" / "pusat" / "k3pro" / "katmanlar.h"

HID = {
    **{0x04 + i: f"KC_{chr(65 + i)}" for i in range(26)},
    **{0x1E + i: f"KC_{(i + 1) % 10}" for i in range(10)},
    0x28: "KC_ENT", 0x29: "KC_ESC", 0x2A: "KC_BSPC", 0x2B: "KC_TAB", 0x2C: "KC_SPC", 0x2D: "KC_MINS",
    0x2E: "KC_EQL", 0x2F: "KC_LBRC", 0x30: "KC_RBRC", 0x31: "KC_BSLS", 0x32: "KC_NUHS", 0x33: "KC_SCLN",
    0x34: "KC_QUOT", 0x35: "KC_GRV", 0x36: "KC_COMM", 0x37: "KC_DOT", 0x38: "KC_SLSH", 0x39: "KC_CAPS",
    **{0x3A + i: f"KC_F{i + 1}" for i in range(12)},
    0x46: "KC_PSCR", 0x47: "KC_SCRL", 0x48: "KC_PAUS", 0x49: "KC_INS", 0x4A: "KC_HOME", 0x4B: "KC_PGUP",
    0x4C: "KC_DEL", 0x4D: "KC_END", 0x4E: "KC_PGDN", 0x4F: "KC_RGHT", 0x50: "KC_LEFT", 0x51: "KC_DOWN",
    0x52: "KC_UP", 0x53: "KC_NUM", 0x54: "KC_PSLS", 0x55: "KC_PAST", 0x56: "KC_PMNS", 0x57: "KC_PPLS",
    0x58: "KC_PENT", **{0x59 + i: f"KC_P{(i + 1) % 10}" for i in range(10)}, 0x63: "KC_PDOT",
    0x64: "KC_NUBS", 0x65: "KC_APP", 0x87: "KC_INT1",
}
DEGISTIRICI = ["KC_LCTL", "KC_LSFT", "KC_LALT", "KC_LGUI", "KC_RCTL", "KC_RSFT", "KC_RALT", "KC_RGUI"]
MEDYA = {
    0xB5: "KC_MNXT", 0xB6: "KC_MPRV", 0xB7: "KC_MSTP", 0xCD: "KC_MPLY", 0xE2: "KC_MUTE", 0xE9: "KC_VOLU",
    0xEA: "KC_VOLD", 0x183: "KC_MSEL", 0x18A: "KC_MAIL", 0x192: "KC_CALC", 0x221: "KC_WSCH", 0x223: "KC_WHOM",
}


def qmk_kodu(b):
    """Fabrika tablosu kaydı -> QMK tuş kodu. G1-G5 ve Rec F13-F18 olur (bilgisayarda atanabilir);
    M1-M4 ve MR klavyede kayıtlı 5 tasarımı seçer (k3pro.c)."""
    a, c, d = b
    if b == (2, 0, 0):
        return "KC_NO"
    if a == 2 and c == 2:
        return HID[d]
    if a == 2 and c == 1:
        assert bin(d).count("1") == 1, b
        return DEGISTIRICI[d.bit_length() - 1]
    if a == 3:
        return MEDYA[c | d << 8]
    if a == 0x0D:
        return f"KC_F{12 + d}"  # G1-G5 -> F13-F17
    if b == (5, 0x19, 0):
        return "KC_F18"  # Rec
    if a == 5 and c == 0x0F:
        return f"TASARIM_{1 + d}"  # M1-M4 -> tasarım 1-4
    if b == (5, 0x25, 0):
        return "TASARIM_5"  # MR -> tasarım 5
    if b == (5, 2, 2):
        return "MO(1)"  # FN
    if b == (5, 0x18, 0x18):
        return "TEKER_MOD"
    raise ValueError(f"çevrilemeyen kayıt {b}")


# FN katmanı: stok FN tablosuna (PROTOKOL.md -> FN katmanı) olabildiğince yakın.
FN = {
    (0, 0): "QK_BOOT",  # FN + Esc: bootloader (stokta boş)
    **{(0, 1 + i): k for i, k in enumerate(
        ["KC_MSEL", "KC_VOLD", "KC_VOLU", "KC_MUTE", "KC_MSTP", "KC_MPRV", "KC_MPLY", "KC_MNXT",
         "KC_MAIL", "KC_WHOM", "KC_CALC", "KC_WSCH"])},
    (0, 14): "EE_CLR",  # FN + PrtSc: varsayılan ayarlar (stoktaki gibi)
    (0, 16): "YAN_MOD",  # FN + Pause: yan LED modu
    (1, 11): "HIZ_AZ",  # FN + * (▼)
    (1, 12): "HIZ_ART",  # FN + - (▲)
    (1, 14): "ISIK_AC_KAPA",  # FN + Ins
    (1, 15): "RENK_ILERI",  # FN + Home
    (1, 16): "DOYGUN_ART",  # FN + PgUp
    (2, 15): "RENK_GERI",  # FN + End
    (2, 16): "DOYGUN_AZ",  # FN + PgDn
    (4, 15): "PARLAK_ART",  # FN + ↑
    (5, 15): "PARLAK_AZ",  # FN + ↓
    (5, 14): "EFEKT_GERI",  # FN + ←
    (5, 16): "EFEKT_ILERI",  # FN + →
    (5, 1): "GU_TOGG",  # FN + LWin: Win kilidi
    (6, 5): "LED_TEST",  # FN + Rec: LED'leri tek tek yakma (eşleme için)
}


def katmanlari_yaz(tablo):
    def izgara(ad, kod):
        satirlar = []
        for r in range(SATIR):
            hucreler = ", ".join(f"{kod(r, c):<13}" for c in range(SUTUN)).rstrip()
            satirlar.append(f"    {{ {hucreler} }}")
        return f"#define {ad} {{ \\\n" + ", \\\n".join(satirlar) + " \\\n}\n"

    govde = [
        "// Üretildi: tools/yol2/qmk_tanim_uret.py (elle değiştirme; betiği değiştirip yeniden üret).",
        "// Izgara = stok tuş tablosu: satır 0-6, sütun 0-19 (LED no = satır x 20 + sütun).",
        "// Satır 6 üst şerit: G1-G5 = F13-F17, Rec = F18, M1-M4 ve MR = TASARIM_1-5 (klavyedeki tasarımlar).",
        "#pragma once",
        "",
        izgara("KATMAN_TEMEL", lambda r, c: qmk_kodu(tablo[(r, c)])),
        izgara("KATMAN_FN", lambda r, c: FN.get((r, c), "KC_TRNS" if tablo[(r, c)] != (2, 0, 0) else "KC_NO")),
    ]
    KATMANLAR.write_text("\n".join(govde), encoding="utf-8")


def tablo_oku():
    fw = IMAJ.read_bytes()
    t = fw[0xD000:0xD000 + SATIR * SUTUN * 3]
    return {(r, c): tuple(t[(c * SATIR + r) * 3:(c * SATIR + r) * 3 + 3]) for r in range(SATIR) for c in range(SUTUN)}


def main():
    tablo = tablo_oku()
    # Her fiziksel tuş fabrika tablosunda dolu olmalı; boş yerde tuş olmamalı.
    for (r, c), (*_, etiket) in FIZIKSEL.items():
        if tablo[(r, c)] == (2, 0, 0):
            sys.exit(f"HATA: {etiket} ({r},{c}) fabrika tablosunda boş")
    dolu_ama_yok = [(r, c) for (r, c), b in tablo.items() if b != (2, 0, 0) and (r, c) not in FIZIKSEL]
    assert sorted(dolu_ama_yok) == [(2, 13), (4, 12)], dolu_ama_yok

    # Klavye yerleşimi: üstten alta, soldan sağa.
    sirali = sorted(FIZIKSEL.items(), key=lambda kv: (kv[1][1], kv[1][0]))
    layout = []
    for (r, c), (x, y, w, h, etiket) in sirali:
        k = {"label": etiket, "matrix": [r, c], "x": x, "y": y}
        if w != 1:
            k["w"] = w
        if h != 1:
            k["h"] = h
        layout.append(k)

    # LED yerleşimi: indeks = satır x 20 + sütun (stok numarası).
    sol = {s: i for i, (s, _) in enumerate(YAN_CIFTLER)}
    sag = {g: i for i, (_, g) in enumerate(YAN_CIFTLER)}
    ledler = []
    for n in range(SATIR * SUTUN):
        r, c = divmod(n, SUTUN)
        if (r, c) in FIZIKSEL:
            x, y, w, h, _ = FIZIKSEL[(r, c)]
            xc, yc = x + w / 2, y + h / 2
            bayrak = 4  # tuş ışığı
            if r == 5 and c in (0, 1, 2, 4, 5, 6, 8) or (r, c) in ((4, 0), (4, 13), (3, 0)):
                bayrak |= 1  # değiştirici
        elif n in sol or n in sag:
            i = sol.get(n, sag.get(n))
            xc = 0 if n in sol else GENISLIK_U
            yc = YAN_Y[i]
            bayrak = 2  # yan ışık (QMK: underglow)
        elif n in BILINMEYEN:
            xc, yc = BILINMEYEN[n]
            xc, yc = xc + 0.5, yc + 0.5
            bayrak = 8  # boş kanal (QMK: gösterge bayrağı; efektler etkilemiyor, LED yok)
        else:
            sys.exit(f"HATA: LED {n} ({r},{c}) hiçbir gruba girmedi")
        ledler.append({"matrix": [r, c], "x": qmk_x(xc), "y": qmk_y(yc), "flags": bayrak})

    tanim = {
        "keyboard_name": "K3 Pro",
        "manufacturer": "Monster Pusat",
        "maintainer": "kisisel",
        "usb": {"vid": "0x0C45", "pid": "0x5104", "device_version": "0.1.0"},
        "features": {
            "bootmagic": True,
            "command": False,
            "console": False,
            "encoder": True,
            "extrakey": True,
            "mousekey": False,
            "nkro": True,
            "rgb_matrix": True,
        },
        "bootmagic": {"matrix": [0, 0]},
        "debounce": 5,
        "development_board": "sn32f240b_shared_matrix",
        "diode_direction": "ROW2COL",
        "matrix_pins": {
            "cols": [f"A{i}" for i in range(15)] + [f"B{i}" for i in range(5)],
            "rows": ["C15", "D11", "D10", "D9", "D8", "D7", "B5"],
        },
        # Stok (0x4764): 2 geçişte bir olay; "ses +" dizisi QMK'de A=D3, B=D4 ile clockwise.
        "encoder": {"rotary": [{"pin_a": "D3", "pin_b": "D4", "resolution": 2}]},
        "indicators": GOSTERGELER,
        "rgb_matrix": {
            "driver": "sn32f2xx",
            "sleep": True,
            "default": {"animation": "cycle_left_right", "val": 160, "speed": 96},
            "animations": {
                a: True
                for a in [
                    "alphas_mods", "gradient_up_down", "gradient_left_right", "breathing", "band_sat",
                    "band_val", "band_spiral_val", "cycle_all", "cycle_left_right", "cycle_up_down",
                    "rainbow_moving_chevron", "cycle_out_in", "cycle_out_in_dual", "cycle_pinwheel",
                    "cycle_spiral", "dual_beacon", "rainbow_beacon", "rainbow_pinwheels", "raindrops",
                    "jellybean_raindrops", "hue_breathing", "hue_pendulum", "hue_wave", "pixel_rain",
                    "typing_heatmap", "digital_rain",  # pixel_flow / pixel_fractal: 490 B RAM, çıkarıldı
                    "solid_reactive_simple", "solid_reactive", "solid_reactive_wide",
                    "solid_reactive_multiwide", "solid_reactive_cross", "solid_reactive_multicross",
                    "solid_reactive_nexus", "solid_reactive_multinexus", "splash", "multisplash",
                    "solid_splash", "solid_multisplash", "starlight", "starlight_dual_hue",
                    "riverflow", "flower_blooming",
                ]
            },
            "layout": ledler,
        },
        "layouts": {"LAYOUT": {"layout": layout}},
    }
    # FN tuşu (satır 5, sütun 5) FN katmanında da FN kalmalı (MO(1) basılıyken KC_TRNS).
    assert qmk_kodu(tablo[(5, 5)]) == "MO(1)" and (5, 5) not in FN
    CIKTI.parent.mkdir(parents=True, exist_ok=True)
    CIKTI.write_text(json.dumps(tanim, ensure_ascii=False, indent=4) + "\n", encoding="utf-8")
    katmanlari_yaz(tablo)
    print(f"{CIKTI.relative_to(KOK)}: {len(layout)} tuş, {len(ledler)} LED")
    print(f"{KATMANLAR.relative_to(KOK)}: temel + FN katmanı")


if __name__ == "__main__":
    main()
