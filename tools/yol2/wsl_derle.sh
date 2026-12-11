#!/usr/bin/env bash
# Yol 2: QMK derler. Sadece derler; klavyeye hiçbir şey yüklemez.
#   wsl_derle.sh                  -> pusat/k3pro:default
#   wsl_derle.sh redragon/k582 default
#   KAYNAK=paylasim/sonixqmk YAMALAR=paylasim/sonixqmk/patches wsl_derle.sh monster/pusat_k3pro default
#     (SonixQMK'ye gönderilecek İngilizce kopya; yollar proje köküne göre)
# Bizim tanım (KAYNAK/keyboards altındaki üretici klasörleri) her seferinde QMK ağacına kopyalanır.
# Çıktı: re/yol2/derleme/<klavye>_<keymap>.bin
set -euo pipefail

KOK="$HOME/pusat-qmk"
PROJE="$(cd "$(dirname "$0")/../.." && pwd)" # betiğin bulunduğu projenin kökü
KLAVYE="${1:-pusat/k3pro}"
KEYMAP="${2:-default}"
KAYNAK="$PROJE/${KAYNAK:-qmk}"
YAMALAR="$PROJE/${YAMALAR:-qmk/yamalar}"

export PATH="$KOK/venv/bin:$KOK/arm/bin:/usr/local/bin:/usr/bin:/bin"
export QMK_HOME="$KOK/qmk_firmware"
cd "$KOK/qmk_firmware"

for d in "$KAYNAK"/keyboards/*/; do
    uretici="$(basename "$d")"
    # QMK'nin kendi klasörünü silmesin: sadece git'in izlemediği (bizim) klasörler değiştirilir.
    if [ -n "$(git ls-files "keyboards/$uretici" | head -1)" ]; then
        echo "keyboards/$uretici QMK ağacında zaten var, üzerine yazılmaz" >&2
        exit 1
    fi
    rm -rf "keyboards/$uretici"
    cp -r "$d" "keyboards/$uretici"
done

# Yamalar: ağaç önce temizlenir, sonra her yama uygulanır. Uygulanamayan yama derlemeyi durdurur.
git checkout -- drivers
for y in "$YAMALAR"/*.patch; do
    git apply --check "$y"
    git apply "$y"
    echo "yama: $(basename "$y")"
done

AD="$(echo "${KLAVYE}_${KEYMAP}" | tr '/' '_')"
# Windows'tan kopyalanan dosyaların zamanı WSL saatinden ileride olabiliyor; eski ara dosya kalmasın.
rm -rf ".build/obj_${AD}" ".build/${AD}".*

make -j"$(nproc)" "${KLAVYE}:${KEYMAP}" SKIP_GIT=yes

mkdir -p "$PROJE/re/yol2/derleme"
cp ".build/${AD}.bin" "$PROJE/re/yol2/derleme/${AD}.bin" 2>/dev/null || cp "${AD}.bin" "$PROJE/re/yol2/derleme/${AD}.bin"
ls -l "$PROJE/re/yol2/derleme/${AD}.bin"
