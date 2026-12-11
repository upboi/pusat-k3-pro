// Asıl keymap: varsayılanla aynı düzen + canlı mod (raw HID, RAM'e yazar). Bkz. docs/CANLI_MOD.md.
#include QMK_KEYBOARD_H
#include "katmanlar.h"

const uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {
    [0] = KATMAN_TEMEL,
    [1] = KATMAN_FN,
};
