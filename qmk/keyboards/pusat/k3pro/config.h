// Pusat K3 Pro (SN32F248B) - QMK ayarları. Kaynak: docs/YOL2_ARASTIRMA.md -> Donanım haritası.
#pragma once

// Tuş taraması: stok firmware sütunu LOW sürüp satırları okuyor (0x2882) -> ROW2COL.
#define MATRIX_UNSELECT_DRIVE_HIGH

// LED satırları, sürücünün beklediği R, B, G sırasıyla (7 satır x 3 = 21 pin).
#define SN32F2XX_RGB_MATRIX_ROW_PINS { C0, C1, C3, C4, C5, C6, C7, C8, C9, C10, C11, C12, B6, B7, B8, B9, B10, B11, C13, A15, C14 }

// PWM sütunlarda (stok gibi: CT16B1 PWM0-14 = A0-A14, PWM16-20 = B0-B4).
// Satırlara verilemez: A15 ile C7, C14 ile B6 aynı PWM kanalına düşüyor ((port*16+pin) % 24).
#define SN32F2XX_PWM_DIRECTION COL2ROW
// Stok: PWMCTRL = 0 (PWM mod 1 = aktif LOW) sütunlarda; satırlarda sadece o fazın pini HIGH.
#define SN32F2XX_PWM_OUTPUT_ACTIVE_LEVEL SN32F2XX_PWM_OUTPUT_ACTIVE_LOW
#define SN32F2XX_RGB_OUTPUT_ACTIVE_LEVEL SN32F2XX_RGB_OUTPUT_ACTIVE_HIGH

// Ayarlar en fazla bu kadar boşta kalınca bir kez flash'a yazılır (k3pro.c).
#define K3_KAYIT_GECIKMESI_MS 3000

// EEPROM emülasyonu (flash'ta aşınma dengelemeli). RAM'de mantıksal boyut kadar önbellek tutuluyor;
// varsayılan 1 KB, 140 LED'le birlikte 8 KB RAM'e sığmıyor. Bizim kalıcı ayarlarımız (QMK çekirdeği +
// 4 bayt k3pro ayarı) 256 baytın çok altında. Flash'taki yedek alan 1 KB (16 sayfa).
#define WEAR_LEVELING_BACKING_SIZE 1024
#define WEAR_LEVELING_LOGICAL_SIZE 256
