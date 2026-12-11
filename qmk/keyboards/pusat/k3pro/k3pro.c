// Pusat K3 Pro - klavye seviyesi kod (Yol 2, QMK).
//
// - FN ile ışık ayarları: değişiklikler RAM'de yapılır, K3_KAYIT_GECIKMESI_MS boşta kalınca tek seferde
//   flash'a yazılır (tekerlek ya da basılı tutulan tuş her adımda yazmasın).
// - Ses tekerleği: ses ya da parlaklık (TEKER_MOD ile), FN basılıyken hep parlaklık.
// - Yan LED modu.
// - Göstergeler: NUM / CAP / SCR keyboard.json'da (B13 / B14 / B15), WIN kilidi burada (B12). Hepsi aktif LOW
//   (stok 0x5090).
// - Tek renkli beyaz LED'ler (üst şerit tuşları, numpad üstü 4 tuş): rengin en parlak kanalı kırmızıya.
// - LED_TEST: LED'leri tek tek yakar.
// - FN basılıyken ipucu: sadece FN ile işe yarayan tuşlar yanar, işe göre renkli.
// - Işık zaman aşımı: ayarlanan dakika boyunca tuşa basılmazsa ışıklar söner, ilk tuşta döner.
// - Tasarımlar: M1-M4 ve MR (M5) klavyede kayıtlı tasarımı seçer, seçili olana tekrar basınca efekte döner.
//   Tasarımlar flash'ta, imajın içinde ayrılmış bölgede; sadece bilgisayar TASARIM_KAYDET deyince yazılır.
// - Canlı mod (RAW_ENABLE): bilgisayar LED renklerini RAM'e yazar, flash'a hiç dokunmaz.
// - K3_BOOTLOADER (RAW_ENABLE): bilgisayardan ROM bootloader'a giriş. Tuşlar / matris yanlış çalışsa da
//   USB çalıştığı sürece yeniden yükleme yapılabilsin diye (FN + Esc ve bootmagic'e ek).
#include <string.h>
#include <hal.h>
#include "k3pro.h"
#ifdef RAW_ENABLE
#    include "raw_hid.h"
#endif

#define LED_SAYISI RGB_MATRIX_LED_COUNT
#define WIN_GOSTERGE B12 // aktif LOW

// Yan LED kanalları (stok firmware 0x90FC listesi).
static const uint8_t yan_ledler[] = {126, 127, 128, 129, 130, 131, 132, 133, 134, 74, 75, 76, 94, 96};

enum { YAN_IZLE, YAN_KAPALI, YAN_SABIT, YAN_MOD_SAYISI };

typedef union {
    uint32_t ham;
    struct {
        uint8_t yan_mod : 2;
        bool    teker_isik : 1;
        uint8_t tasarim : 3; // 0 = efekt, 1-5 = kayıtlı tasarım
        uint8_t isik_dk : 8; // ışık zaman aşımı, dakika (0 = yok)
    };
} k3_ayar_t;

static k3_ayar_t ayar;
static bool      rgb_kayit_bekliyor;
static bool      kb_kayit_bekliyor;
static uint32_t  kayit_zamani;

static void rgb_kaydet_planla(void) {
    rgb_kayit_bekliyor = true;
    kayit_zamani       = timer_read32();
}

static void kb_kaydet_planla(void) {
    kb_kayit_bekliyor = true;
    kayit_zamani      = timer_read32();
}

void eeconfig_init_kb(void) {
    ayar.ham     = 0;
    ayar.isik_dk = K3_ISIK_DK_VARSAYILAN;
    eeconfig_update_kb(ayar.ham);
    eeconfig_init_user();
}

static bool uykuda;

void keyboard_pre_init_kb(void) {
    gpio_set_pin_output(WIN_GOSTERGE);
    gpio_write_pin_high(WIN_GOSTERGE);
    keyboard_pre_init_user();
}

static void tasarim_gecerli_guncelle(void);
static uint8_t tasarim_gecerli; // kayıtlı tasarımlar, bit 0 = M1

void keyboard_post_init_kb(void) {
    ayar.ham = eeconfig_read_kb();
    if (ayar.yan_mod >= YAN_MOD_SAYISI) ayar.yan_mod = YAN_IZLE;
    tasarim_gecerli_guncelle();
    if (ayar.tasarim > K3_TASARIM_SAYISI || (ayar.tasarim && !(tasarim_gecerli & (1 << (ayar.tasarim - 1))))) {
        ayar.tasarim = 0; // tasarımlar silinmiş (firmware güncellemesi): efekt
    }
    keyboard_post_init_user();
}

void suspend_power_down_kb(void) {
    uykuda = true;
    gpio_write_pin_high(WIN_GOSTERGE);
    suspend_power_down_user();
}

void suspend_wakeup_init_kb(void) {
    uykuda = false;
    suspend_wakeup_init_user();
}

// Stok gibi: G1-G5, Rec, M1-M4, MR ve numpad üstündeki 4 tuşun LED'i tek renkli beyaz, kırmızı kanalda
// (yeşil / mavi kanalları hiçbir şey yakmıyor). Rengin en parlak kanalı parlaklık olur: her efektte ve
// tasarımda yanarlar, hep beyaz. Sürücü yaması 03 bu kancayı her renk yazımında çağırır.
void sn32f2xx_renk_kb(int i, uint8_t *r, uint8_t *g, uint8_t *b) {
    bool beyaz = (i >= 120 && i <= 125) || (i >= 135 && i <= 139) || i == 13 || (i >= 17 && i <= 19);
    if (!beyaz) return;
    uint8_t v = *r > *g ? *r : *g;
    if (*b > v) v = *b;
    *r = v;
    *g = 0;
    *b = 0;
}

void housekeeping_task_kb(void) {
    gpio_write_pin(WIN_GOSTERGE, uykuda || !keymap_config.no_gui); // HIGH = sönük

    if ((rgb_kayit_bekliyor || kb_kayit_bekliyor) && timer_elapsed32(kayit_zamani) > K3_KAYIT_GECIKMESI_MS) {
        if (rgb_kayit_bekliyor) {
            // Bütün RGB ayar yapısını tek seferde yazdırır (ışık kapalıyken de çalışır).
            rgb_matrix_set_flags(rgb_matrix_get_flags());
            rgb_kayit_bekliyor = false;
        }
        if (kb_kayit_bekliyor) {
            eeconfig_update_kb(ayar.ham);
            kb_kayit_bekliyor = false;
        }
    }
    housekeeping_task_user();
}

// newlib'in rand()'ı assert -> fprintf zinciriyle bütün stdio'yu çekiyor (~400 bayt RAM; çipte 8 KB var).
// Animasyonlara küçük bir xorshift yeter.
static uint32_t rastgele = 2463534242UL;

int rand(void) {
    rastgele ^= rastgele << 13;
    rastgele ^= rastgele >> 17;
    rastgele ^= rastgele << 5;
    return (int)(rastgele & 0x7FFFFFFF);
}

void srand(unsigned int tohum) {
    rastgele = tohum ? tohum : 2463534242UL;
}

// ---------------------------------------------------------------------------------------------------
// LED_TEST: sadece bir LED beyaz yanar. ← → bir, ↑ ↓ yirmi adım; Enter numarayı yazar; Esc çıkar.

static bool    test_acik;
static uint8_t test_led;

static void test_adim(int8_t adim) {
    test_led = (uint8_t)((test_led + LED_SAYISI + adim) % LED_SAYISI);
}

static bool test_tusu(uint16_t kod, bool basildi) {
    if (!basildi) return false;
    switch (kod) {
        case KC_RGHT: test_adim(1); break;
        case KC_LEFT: test_adim(-1); break;
        case KC_DOWN: test_adim(20); break;
        case KC_UP: test_adim(-20); break;
        case KC_ENT:
        case KC_PENT: {
            char yazi[5];
            yazi[0] = '0' + test_led / 100;
            yazi[1] = '0' + test_led / 10 % 10;
            yazi[2] = '0' + test_led % 10;
            yazi[3] = ' ';
            yazi[4] = 0;
            send_string(yazi);
            break;
        }
        case KC_ESC: test_acik = false; break;
        default: return true; // diğer tuşlar normal çalışır
    }
    return false;
}

// ---------------------------------------------------------------------------------------------------
// Tasarımlar (M1-M4, MR = M5)
//
// Her tasarım 7 flash sayfası (448 bayt): 140 LED x RGB, sonra "K3T" + biçim sürümü ve 2 bayt Fletcher-16
// sağlaması. İmza ya da sağlama tutmazsa tasarım yok sayılır (ör. yazma yarıda kaldıysa).
//
// Bölge imajın bir parçası (.rodata): linker yerini ayırır, kodla çakışamaz. Firmware güncellemesi bütün
// imajı yazdığı için tasarımları siler; program bilgisayardaki kopyadan yeniden kaydeder.

#define TASARIM_SAYFA 64
#define TASARIM_RENK (LED_SAYISI * 3)
#define TASARIM_BOYU ((TASARIM_RENK + 6 + TASARIM_SAYFA - 1) / TASARIM_SAYFA * TASARIM_SAYFA)
_Static_assert(TASARIM_BOYU == 448, "tasarım 7 sayfa olmalı");

// volatile: içerik çalışırken flash denetleyicisiyle değişiyor; derleyici "hep sıfır" diye okumaları katlamasın.
__attribute__((section(".rodata.k3_tasarim"), aligned(TASARIM_SAYFA), used))
static const volatile uint8_t tasarim_alani[K3_TASARIM_SAYISI][TASARIM_BOYU] = {{0}};

static const uint8_t tasarim_imzasi[4] = {'K', '3', 'T', 1};

static uint16_t fletcher(uint8_t (*bayt)(uint16_t), uint16_t n) {
    uint16_t a = 0, b = 0;
    for (uint16_t i = 0; i < n; i++) {
        a = (a + bayt(i)) % 255;
        b = (b + a) % 255;
    }
    return (uint16_t)(b << 8 | a);
}

static uint8_t kontrol_tasarim;
static uint8_t flastaki_bayt(uint16_t i) {
    return tasarim_alani[kontrol_tasarim][i];
}

static bool tasarim_kayitli_mi(uint8_t n) { // n: 0-4
    const volatile uint8_t *t = tasarim_alani[n];
    for (uint8_t i = 0; i < sizeof(tasarim_imzasi); i++) {
        if (t[TASARIM_RENK + i] != tasarim_imzasi[i]) return false;
    }
    kontrol_tasarim = n;
    uint16_t s = fletcher(flastaki_bayt, TASARIM_RENK);
    return t[TASARIM_RENK + 4] == (s & 0xFF) && t[TASARIM_RENK + 5] == (s >> 8);
}

static void tasarim_gecerli_guncelle(void) {
    tasarim_gecerli = 0;
    for (uint8_t n = 0; n < K3_TASARIM_SAYISI; n++) {
        if (tasarim_kayitli_mi(n)) tasarim_gecerli |= 1 << n;
    }
}

static uint8_t olcekle(uint8_t c, uint8_t v) {
    return (uint16_t)c * v / RGB_MATRIX_MAXIMUM_BRIGHTNESS;
}

// ---------------------------------------------------------------------------------------------------
// Işık zaman aşımı

static uint32_t son_hid_aktif; // bilgisayar K3_AKTIF gönderdi

static bool isik_uyuyor(void) {
    if (!ayar.isik_dk) return false;
    const uint32_t sure = (uint32_t)ayar.isik_dk * 60000;
    return last_input_activity_elapsed() > sure && timer_elapsed32(son_hid_aktif) > sure;
}

// ---------------------------------------------------------------------------------------------------
// FN ipucu: FN basılıyken FN katmanında işi olan tuşlar işe göre renkli yanar, gerisi söner.

static rgb_t fn_rengi(uint16_t kod) {
    switch (kod) {
        case KC_TRNS:
        case KC_NO: return (rgb_t){.r = 0, .g = 0, .b = 0};
        case QK_BOOT:
        case EE_CLR: return (rgb_t){.r = 255, .g = 0, .b = 0};   // dikkat: bootloader, varsayılan ayarlar
        case MO(1): return (rgb_t){.r = 255, .g = 255, .b = 255}; // FN tuşunun kendisi
        case GU_TOGG: return (rgb_t){.r = 0, .g = 255, .b = 60};  // Win kilidi
    }
    if (IS_KB_KEYCODE(kod)) return (rgb_t){.r = 255, .g = 150, .b = 0}; // ışık ayarları, LED testi
    return (rgb_t){.r = 0, .g = 110, .b = 255};                         // medya ve uygulamalar
}

// ---------------------------------------------------------------------------------------------------
// Canlı mod

#ifdef RAW_ENABLE
static bool     canli_acik;
static uint32_t canli_son;
static uint16_t canli_sure_ms = 2000;
static uint8_t  canli_maske[(LED_SAYISI + 7) / 8];
static rgb_t    canli_renk[LED_SAYISI];

// Canlı tampondaki tasarımı (bilgisayar RENK / DOLDUR ile yükler) n. yere (0-4) yazar. Sadece içeriği
// değişen sayfalar silinip yazılır. Sonra flash'ı tamponla karşılaştırır.
static uint16_t yazilan_saglama;
static uint8_t tampondaki_bayt(uint16_t i) {
    rgb_t c = canli_renk[i / 3];
    return i % 3 == 0 ? c.r : i % 3 == 1 ? c.g : c.b;
}
static uint8_t istenen_bayt(uint16_t i) {
    if (i < TASARIM_RENK) return tampondaki_bayt(i);
    i -= TASARIM_RENK;
    if (i < sizeof(tasarim_imzasi)) return tasarim_imzasi[i];
    if (i == 4) return yazilan_saglama & 0xFF;
    if (i == 5) return yazilan_saglama >> 8;
    return 0;
}

static uint8_t tasarim_kaydet(uint8_t n, uint8_t *yazilan, bool *dogru) {
    *yazilan = 0;
    *dogru   = false;
    if (n >= K3_TASARIM_SAYISI) return K3_DURUM_HATA;
    yazilan_saglama = fletcher(tampondaki_bayt, TASARIM_RENK);

    const uintptr_t bolge_basi = (uintptr_t)&tasarim_alani[0][0];
    const uintptr_t bolge_sonu = bolge_basi + sizeof(tasarim_alani);
    BaseFlash      *flash      = (BaseFlash *)&EFLD1;
    uint8_t         durum      = K3_DURUM_TAMAM;
    uint8_t         sayfa[TASARIM_SAYFA] __attribute__((aligned(4)));

    if (eflStart(&EFLD1, NULL) != HAL_RET_SUCCESS) return K3_DURUM_FLASH;
    for (uint16_t s = 0; s < TASARIM_BOYU / TASARIM_SAYFA && durum == K3_DURUM_TAMAM; s++) {
        bool ayni = true;
        for (uint8_t j = 0; j < TASARIM_SAYFA; j++) {
            sayfa[j] = istenen_bayt(s * TASARIM_SAYFA + j);
            if (sayfa[j] != tasarim_alani[n][s * TASARIM_SAYFA + j]) ayni = false;
        }
        if (ayni) continue;

        const uintptr_t adres = (uintptr_t)&tasarim_alani[n][s * TASARIM_SAYFA];
        // Güvenlik: sadece tasarım bölgesinin içinde, sayfaya hizalı.
        if (adres < bolge_basi || adres + TASARIM_SAYFA > bolge_sonu || adres % TASARIM_SAYFA != 0) {
            durum = K3_DURUM_HATA;
            break;
        }
        if (flashStartEraseSector(flash, adres / TASARIM_SAYFA) != FLASH_NO_ERROR || flashWaitErase(flash) != FLASH_NO_ERROR) {
            durum = K3_DURUM_FLASH;
            break;
        }
        for (uint8_t j = 0; j < TASARIM_SAYFA; j += 4) {
            if (flashProgram(flash, adres + j, 4, &sayfa[j]) != FLASH_NO_ERROR) {
                durum = K3_DURUM_FLASH;
                break;
            }
        }
        (*yazilan)++;
    }
    eflStop(&EFLD1);

    *dogru = true;
    for (uint16_t i = 0; i < TASARIM_BOYU; i++) {
        if (tasarim_alani[n][i] != istenen_bayt(i)) {
            *dogru = false;
            break;
        }
    }
    tasarim_gecerli_guncelle();
    if (ayar.tasarim && !(tasarim_gecerli & (1 << (ayar.tasarim - 1)))) ayar.tasarim = 0;
    return durum;
}

static bool canli_suruyor(void) {
    if (canli_acik && timer_elapsed32(canli_son) > canli_sure_ms) {
        canli_acik = false; // program çöktü ya da kapandı: kendi efektine dön
    }
    return canli_acik;
}

static void canli_isle(uint8_t *v, uint8_t uzunluk) {
    if (uzunluk < 2 || v[1] != K3_IMZA) return;
    uint8_t durum = K3_DURUM_TAMAM;
    switch (v[0]) {
        case K3_MERHABA:
            v[2] = K3_PROTOKOL_SURUMU;
            v[3] = LED_SAYISI;
            v[4] = MATRIX_ROWS;
            v[5] = MATRIX_COLS;
            v[6] = canli_suruyor();
            v[7] = K3_TASARIM_SAYISI;
            v[8] = ayar.tasarim;
            v[9] = tasarim_gecerli;
            break;
        case K3_CANLI_AC:
            canli_sure_ms = v[2] ? (uint16_t)v[2] * 100 : 2000;
            if (!canli_acik) memset(canli_maske, 0xFF, sizeof(canli_maske));
            canli_acik = true;
            break;
        case K3_CANLI_KAPAT:
            canli_acik = false;
            break;
        case K3_MASKE:
            if (2 + sizeof(canli_maske) > uzunluk) {
                durum = K3_DURUM_HATA;
                break;
            }
            memcpy(canli_maske, &v[2], sizeof(canli_maske));
            break;
        case K3_RENK: {
            uint8_t ilk = v[2], adet = v[3];
            if (adet > 9 || 4 + adet * 3 > uzunluk || ilk + adet > LED_SAYISI) {
                durum = K3_DURUM_HATA;
                break;
            }
            for (uint8_t i = 0; i < adet; i++) {
                canli_renk[ilk + i] = (rgb_t){.r = v[4 + i * 3], .g = v[5 + i * 3], .b = v[6 + i * 3]};
            }
            break;
        }
        case K3_DOLDUR:
            for (uint8_t i = 0; i < LED_SAYISI; i++) {
                canli_renk[i] = (rgb_t){.r = v[2], .g = v[3], .b = v[4]};
            }
            break;
        case K3_TUT:
            break;
        case K3_AKTIF:
            son_hid_aktif = timer_read32();
            break;
        case K3_TASARIM_KAYDET: {
            uint8_t n = v[2], yazilan;
            bool    dogru;
            if (n < 1 || n > K3_TASARIM_SAYISI) {
                durum = K3_DURUM_HATA;
                break;
            }
            durum = tasarim_kaydet(n - 1, &yazilan, &dogru);
            v[3]  = yazilan;
            v[4]  = dogru;
            break;
        }
        case K3_TASARIM_OKU: {
            uint8_t n = v[2], ilk = v[3], adet = v[4];
            if (n < 1 || n > K3_TASARIM_SAYISI || adet > 9 || 5 + adet * 3 > uzunluk || ilk + adet > LED_SAYISI) {
                durum = K3_DURUM_HATA;
                break;
            }
            for (uint8_t i = 0; i < adet * 3; i++) {
                v[5 + i] = tasarim_alani[n - 1][ilk * 3 + i];
            }
            break;
        }
        case K3_TASARIM_SEC: {
            uint8_t n = v[2];
            if (n > K3_TASARIM_SAYISI || (n && !(tasarim_gecerli & (1 << (n - 1))))) {
                durum = K3_DURUM_HATA;
                break;
            }
            ayar.tasarim = n;
            kb_kaydet_planla();
            break;
        }
        case K3_EFEKT_OKU:
            v[2]  = rgb_matrix_get_mode();
            v[3]  = rgb_matrix_get_hue();
            v[4]  = rgb_matrix_get_sat();
            v[5]  = rgb_matrix_get_val();
            v[6]  = rgb_matrix_get_speed();
            v[7]  = rgb_matrix_is_enabled();
            v[8]  = RGB_MATRIX_EFFECT_MAX - 1;
            v[9]  = RGB_MATRIX_MAXIMUM_BRIGHTNESS;
            v[10] = ayar.yan_mod;
            v[11] = ayar.isik_dk;
            break;
        case K3_EFEKT_AYARLA: {
            uint8_t mod = v[2], yan = v[8];
            if (mod < 1 || mod >= RGB_MATRIX_EFFECT_MAX || yan >= YAN_MOD_SAYISI) {
                durum = K3_DURUM_HATA;
                break;
            }
            // Aynı efekt yeniden seçilince animasyon baştan başlamasın.
            if (mod != rgb_matrix_get_mode()) rgb_matrix_mode_noeeprom(mod);
            rgb_matrix_sethsv_noeeprom(v[3], v[4], v[5]);
            rgb_matrix_set_speed_noeeprom(v[6]);
            if (v[7] != rgb_matrix_is_enabled()) {
                if (v[7]) {
                    rgb_matrix_enable_noeeprom();
                } else {
                    rgb_matrix_disable_noeeprom();
                }
            }
            rgb_kaydet_planla();
            if (yan != ayar.yan_mod || ((v[9] & 1) && ayar.tasarim) || v[10] != ayar.isik_dk) {
                ayar.yan_mod = yan;
                ayar.isik_dk = v[10];
                if (v[9] & 1) ayar.tasarim = 0;
                kb_kaydet_planla();
            }
            break;
        }
        case K3_BOOTLOADER: {
            static const uint8_t dizi[8] = K3_BOOT_DIZISI;
            if (uzunluk < 10 || memcmp(&v[2], dizi, sizeof(dizi)) != 0) {
                durum = K3_DURUM_HATA;
                break;
            }
            v[1] = K3_DURUM_TAMAM;
            raw_hid_send(v, uzunluk);
            wait_ms(20);      // cevap bilgisayara ulaşsın
            reset_keyboard(); // RAM'e işaret + sistem sıfırlama -> ROM bootloader (0C45:7040)
            return;
        }
        default:
            return; // bizim komut değil
    }
    canli_son = timer_read32();
    v[1]      = durum;
    raw_hid_send(v, uzunluk);
}

#    ifdef VIA_ENABLE
void raw_hid_receive_kb(uint8_t *data, uint8_t length) {
    canli_isle(data, length);
}
#    else
void raw_hid_receive(uint8_t *data, uint8_t length) {
    canli_isle(data, length);
}
#    endif
#endif // RAW_ENABLE

// ---------------------------------------------------------------------------------------------------
// Işık katmanları: efekt -> yan LED modu -> canlı mod -> LED testi (en üstte).

bool rgb_matrix_indicators_advanced_kb(uint8_t led_min, uint8_t led_max) {
    if (!rgb_matrix_indicators_advanced_user(led_min, led_max)) return false;

    if (ayar.yan_mod != YAN_IZLE) {
        rgb_t yan = {0, 0, 0};
        if (ayar.yan_mod == YAN_SABIT) {
            hsv_t h = rgb_matrix_get_hsv();
            yan     = hsv_to_rgb(h);
        }
        for (uint8_t i = 0; i < ARRAY_SIZE(yan_ledler); i++) {
            RGB_MATRIX_INDICATOR_SET_COLOR(yan_ledler[i], yan.r, yan.g, yan.b);
        }
    }

    // Tasarımlar ve canlı mod genel parlaklığa (FN + ↑ ↓, tekerlek) uyar.
    const uint8_t v = rgb_matrix_get_val();

    if (ayar.tasarim && (tasarim_gecerli & (1 << (ayar.tasarim - 1)))) {
        const volatile uint8_t *t = tasarim_alani[ayar.tasarim - 1];
        for (uint8_t i = led_min; i < led_max; i++) {
            rgb_matrix_set_color(i, olcekle(t[i * 3], v), olcekle(t[i * 3 + 1], v), olcekle(t[i * 3 + 2], v));
        }
        // M1-M4 ve MR ışıkları da tasarımın parçası: gösterge istenirse tasarımda boyanır.
    }

#ifdef RAW_ENABLE
    if (canli_suruyor()) {
        for (uint8_t i = led_min; i < led_max; i++) {
            if (canli_maske[i / 8] & (1 << (i % 8))) {
                rgb_matrix_set_color(i, olcekle(canli_renk[i].r, v), olcekle(canli_renk[i].g, v), olcekle(canli_renk[i].b, v));
            }
        }
    }
#endif

    if (IS_LAYER_ON(1)) {
        for (uint8_t i = led_min; i < led_max; i++) {
            keypos_t konum = {.row = i / MATRIX_COLS, .col = i % MATRIX_COLS};
            uint16_t kod   = keymap_key_to_keycode(1, konum);
            // FN tuşu FN katmanında KC_TRNS: temel katmandaki MO(1)'e bakılır.
            if (kod == KC_TRNS && keymap_key_to_keycode(0, konum) == MO(1)) kod = MO(1);
            rgb_t c = fn_rengi(kod);
            rgb_matrix_set_color(i, olcekle(c.r, v), olcekle(c.g, v), olcekle(c.b, v));
        }
    }

    if (isik_uyuyor()) {
        for (uint8_t i = led_min; i < led_max; i++) {
            rgb_matrix_set_color(i, 0, 0, 0);
        }
    }

    if (test_acik) {
        for (uint8_t i = led_min; i < led_max; i++) {
            if (i == test_led) {
                rgb_matrix_set_color(i, 255, 255, 255);
            } else {
                rgb_matrix_set_color(i, 0, 0, 0);
            }
        }
    }
    return false;
}

// ---------------------------------------------------------------------------------------------------
// Tuşlar ve tekerlek

static void parlaklik(bool artir) {
    if (artir) {
        rgb_matrix_increase_val_noeeprom();
    } else {
        rgb_matrix_decrease_val_noeeprom();
    }
    rgb_kaydet_planla();
}

bool encoder_update_kb(uint8_t index, bool clockwise) {
    if (!encoder_update_user(index, clockwise)) return false;
    if (ayar.teker_isik || IS_LAYER_ON(1)) {
        parlaklik(clockwise);
    } else {
        tap_code_delay(clockwise ? KC_VOLU : KC_VOLD, 10);
    }
    return false;
}

bool process_record_kb(uint16_t kod, keyrecord_t *kayit) {
    if (test_acik && !test_tusu(kod, kayit->event.pressed)) return false;
    if (!process_record_user(kod, kayit)) return false;
    if (!kayit->event.pressed) return true;

    switch (kod) {
        case TEKER_MOD:
            ayar.teker_isik = !ayar.teker_isik;
            kb_kaydet_planla();
            return false;
        case YAN_MOD:
            ayar.yan_mod = (ayar.yan_mod + 1) % YAN_MOD_SAYISI;
            kb_kaydet_planla();
            return false;
        case LED_TEST:
            test_acik = !test_acik;
            test_led  = 0;
            return false;
        case TASARIM_1 ... TASARIM_5: {
            uint8_t n = kod - TASARIM_1 + 1;
            if (ayar.tasarim == n) {
                ayar.tasarim = 0; // seçili olana tekrar basınca efekt
            } else if (tasarim_gecerli & (1 << (n - 1))) {
                ayar.tasarim = n;
            } else {
                return false; // bu M'de kayıtlı tasarım yok
            }
            kb_kaydet_planla();
            return false;
        }
        case PARLAK_ART: parlaklik(true); return false;
        case PARLAK_AZ: parlaklik(false); return false;
        case HIZ_ART: rgb_matrix_increase_speed_noeeprom(); break;
        case HIZ_AZ: rgb_matrix_decrease_speed_noeeprom(); break;
        case EFEKT_ILERI: rgb_matrix_step_noeeprom(); break;
        case EFEKT_GERI: rgb_matrix_step_reverse_noeeprom(); break;
        case RENK_ILERI: rgb_matrix_increase_hue_noeeprom(); break;
        case RENK_GERI: rgb_matrix_decrease_hue_noeeprom(); break;
        case DOYGUN_ART: rgb_matrix_increase_sat_noeeprom(); break;
        case DOYGUN_AZ: rgb_matrix_decrease_sat_noeeprom(); break;
        case ISIK_AC_KAPA: rgb_matrix_toggle_noeeprom(); break;
        default: return true;
    }
    rgb_kaydet_planla();
    return false;
}
