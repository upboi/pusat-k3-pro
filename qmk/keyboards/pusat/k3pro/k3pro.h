// Pusat K3 Pro - klavyeye özel tuş kodları ve canlı mod protokolü.
#pragma once

#include "quantum.h"

enum k3_tuslari {
    TEKER_MOD = QK_KB_0, // ses tekerleği: ses <-> parlaklık (stoktaki numpad üstü ilk tuş)
    PARLAK_ART,
    PARLAK_AZ,
    HIZ_ART,
    HIZ_AZ,
    EFEKT_ILERI,
    EFEKT_GERI,
    RENK_ILERI,
    RENK_GERI,
    DOYGUN_ART,
    DOYGUN_AZ,
    ISIK_AC_KAPA,
    YAN_MOD,  // yan LED'ler: efekti izle / kapalı / sabit renk
    LED_TEST, // LED'leri tek tek yak (eşleme için)
    TASARIM_1, // M1-M4 ve MR: klavyede kayıtlı tasarımı seç; seçili olana tekrar basınca efekte dön
    TASARIM_2,
    TASARIM_3,
    TASARIM_4,
    TASARIM_5,
};

// Canlı mod (raw HID, 32 baytlık rapor). Ayrıntı: docs/CANLI_MOD.md.
// Bayt 0 = komut, bayt 1 = 'K' (0x4B). Cevap aynı rapor, bayt 1 = durum (0 = tamam).
#define K3_IMZA 0x4B
enum k3_komutlari {
    K3_MERHABA = 0x50, // -> surum, led sayısı, satır, sütun, canlı açık mı
    K3_CANLI_AC,       // [2] = zaman aşımı (x100 ms, 0 = 2 sn)
    K3_CANLI_KAPAT,
    K3_MASKE,          // [2..19] = 140 bitlik maske (LED i -> bayt i/8, bit i%8)
    K3_RENK,           // [2] = ilk LED, [3] = adet (<= 9), [4..] = R G B ...
    K3_DOLDUR,         // [2..4] = R G B, bütün canlı tampon
    K3_TUT,            // sadece zaman aşımını yeniler
    K3_BOOTLOADER,     // [2..9] = K3_BOOT_DIZISI -> cevap, sonra ROM bootloader (tuşlardan bağımsız kurtarma)
    // Sürüm 2: klavyede saklanan tasarımlar (flash'a yazar, sadece bilgisayar isteyince).
    K3_TASARIM_KAYDET, // 0x58: [2] = tasarım 1-5. Canlı tamponu flash'a yazar -> [3] yazılan sayfa, [4] doğrulandı
    K3_TASARIM_OKU,    // 0x59: [2] = tasarım 1-5, [3] = ilk LED, [4] = adet (<= 9) -> [5..] R G B ...
    K3_TASARIM_SEC,    // 0x5A: [2] = 0 (efekt) ya da 1-5 (kayıtlı olmalı)
    // Sürüm 2: klavyenin kendi efektleri (FN tuşlarıyla aynı ayarlar).
    K3_EFEKT_OKU,      // 0x5B: -> [2] efekt, [3] renk (H), [4] doygunluk, [5] parlaklık, [6] hız, [7] ışık açık,
                       //          [8] efekt sayısı, [9] en yüksek parlaklık, [10] yan LED modu,
                       //          [11] ışık zaman aşımı (dk, 0 = yok)
    K3_EFEKT_AYARLA,   // 0x5C: [2] efekt, [3] H, [4] S, [5] V, [6] hız, [7] ışık açık, [8] yan LED modu,
                       //       [9] bit 0 = seçili tasarımı kapat (efekt görünsün), [10] ışık zaman aşımı (dk).
                       //       Flash'a 3 sn boşta kalınca.
    K3_AKTIF,          // 0x5D: kullanıcı bilgisayarda etkin (ör. fare): ışık zaman aşımı sayacını sıfırlar
};
// Stok firmware'in bootloader dizisiyle aynı (0x5AA555AA, 0xCC3300FF). Yanlışlıkla tetiklenmesin diye şart.
#define K3_BOOT_DIZISI {0xAA, 0x55, 0xA5, 0x5A, 0xFF, 0x00, 0x33, 0xCC}
#define K3_PROTOKOL_SURUMU 2
#define K3_DURUM_TAMAM 0
#define K3_DURUM_HATA 1
#define K3_DURUM_FLASH 2 // flash silme / yazma hatası
// MERHABA cevabı (sürüm 2): [7] tasarım sayısı, [8] seçili tasarım (0 = efekt), [9] kayıtlı tasarımlar (bit 0 = M1)
#define K3_TASARIM_SAYISI 5
// Bu kadar dakika tuşa basılmazsa (ve bilgisayar K3_AKTIF göndermezse) ışıklar söner; ilk tuşta döner.
// Varsayılan = Windows'un fişe takılıyken ekran kapanma süresi (30 dk).
#define K3_ISIK_DK_VARSAYILAN 30
