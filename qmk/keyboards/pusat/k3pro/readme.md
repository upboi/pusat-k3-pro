# Pusat K3 Pro (QMK)

Monster Pusat K3 Pro (SN32F248B) için QMK tanımı. Lisans: GPL-2.0-or-later (`qmk/LICENSE`).
Aynı tanımın İngilizcesi SonixQMK'ye gönderildi (`keyboards/monster/pusat_k3pro`).

- Ayrıntılar: `docs/YOL2_ARASTIRMA.md` → QMK tanımı ve derleme; canlı mod: `docs/CANLI_MOD.md`.
- `keyboard.json` ve `katmanlar.h` üretilir: `py -I tools/yol2/qmk_tanim_uret.py` (fabrika imajı gerekir).
- Derleme (WSL): `tools/yol2/wsl_kur.sh` bir kez, sonra `tools/yol2/wsl_derle.sh pusat/k3pro pusat`.
  `pusat` keymap'i asıl olan (canlı mod açık); `default` aynı düzen, canlı modsuz.
- Bootloader: FN + Esc, ya da Esc basılıyken USB'yi tak.
- Yükleme: `docs/QMK_KURULUM.md`; kurallar `docs/GUVENLIK.md`.
