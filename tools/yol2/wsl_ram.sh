#!/usr/bin/env bash
# Derlenmiş QMK imajının RAM kullanımı: bölümler ve en büyük RAM sembolleri.
#   wsl_ram.sh pusat_k3pro_default
set -euo pipefail
export PATH="$HOME/pusat-qmk/arm/bin:/usr/bin:/bin"
cd "$HOME/pusat-qmk/qmk_firmware/.build"
ELF="${1:-pusat_k3pro_default}.elf"
arm-none-eabi-size -A "$ELF" | grep -v '^\.debug\|^\.comment\|^\.ARM'
echo "== en büyük RAM sembolleri"
arm-none-eabi-nm --size-sort -S "$ELF" | awk '$3 ~ /^[bBdD]$/' | tail -"${2:-25}"
