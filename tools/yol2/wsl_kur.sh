#!/usr/bin/env bash
# Yol 2: SonixQMK derleme ortamını WSL'de kullanıcı klasörüne kurar. Root gerekmez.
#   ~/pusat-qmk/arm         Arm GNU araç zinciri (resmi, sha256 doğrulanır)
#   ~/pusat-qmk/qmk_firmware  SonixQMK sn32_develop (sığ klon, sadece gereken alt modüller)
#   ~/pusat-qmk/venv        QMK'nin Python bağımlılıkları
# Tekrar çalıştırılabilir: hazır olan adımları atlar.
set -euo pipefail

KOK="$HOME/pusat-qmk"
SURUM="13.3.rel1"
AD="arm-gnu-toolchain-${SURUM}-x86_64-arm-none-eabi"
URL="https://developer.arm.com/-/media/Files/downloads/gnu/${SURUM}/binrel/${AD}.tar.xz"

mkdir -p "$KOK"
cd "$KOK"

if [ ! -x "$KOK/arm/bin/arm-none-eabi-gcc" ]; then
    echo "== Arm araç zinciri $SURUM"
    curl -fL --retry 3 -o "${AD}.tar.xz" "$URL"
    curl -fL --retry 3 -o "${AD}.tar.xz.sha256asc" "${URL}.sha256asc"
    sha256sum -c "${AD}.tar.xz.sha256asc"
    rm -rf arm "$AD"
    tar -xf "${AD}.tar.xz"
    mv "$AD" arm
    rm -f "${AD}.tar.xz"
fi
"$KOK/arm/bin/arm-none-eabi-gcc" --version | head -1

if [ ! -d "$KOK/qmk_firmware/.git" ]; then
    echo "== SonixQMK"
    git clone --depth 1 -b sn32_develop https://github.com/SonixQMK/qmk_firmware "$KOK/qmk_firmware"
fi
cd "$KOK/qmk_firmware"
git log -1 --format='%H %cd'
echo "== alt modüller (chibios, chibios-contrib, printf, lufa)"
git submodule update --init --depth 1 lib/chibios lib/chibios-contrib lib/printf lib/lufa

# Ubuntu'da python3-venv (ensurepip) yoksa venv pip'siz kurulur; paketleri sistemin pip'i
# `--python` ile venv'e yükler. Root gerekmez.
if [ ! -x "$KOK/venv/bin/python" ]; then
    echo "== Python ortamı"
    rm -rf "$KOK/venv"
    python3 -m venv --without-pip "$KOK/venv"
fi
python3 -m pip --python "$KOK/venv/bin/python" install -q -r requirements.txt qmk
echo "== HAZIR"
