// Varsayılan keymap: stok tuş düzeni + FN katmanı. Canlı mod yok (bkz. keymaps/pusat).
#include QMK_KEYBOARD_H
#include "katmanlar.h"

const uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {
    [0] = KATMAN_TEMEL,
    [1] = KATMAN_FN,
};
