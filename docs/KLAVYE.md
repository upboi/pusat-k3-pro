# Klavye: Fiziksel Yapı ve Klavye Üstü İşlevler

Kaynaklar: klavyenin kullanım kılavuzu (23 sayfa, 7 dil; İngilizce s. 3-5, Türkçe s. 9-11, klavye çizimi
s. 2), klavyenin fotoğrafları, orijinal programın `Main.ini` dosyası ve firmware analizi. Kılavuz ve
fotoğraflar depoda yok.

Kılavuzun metni `pdftotext -enc UTF-8` ile çıkıyor (`-enc` verilmezse ok işaretleri ve Türkçe harfler bozuluyor).

## Fiziksel yerleşim

Kılavuz s. 2'deki çizim, fotoğraflar ve `Main.ini` birbiriyle uyumlu:

- **Tam boy, numpad'li, ISO Türkçe Q.** `Main.ini` 107 tuş tanımlıyor (numpad ve ISO'daki `<` tuşu
  `KEY_056` dahil).
- **Üst şerit**, soldan sağa: küçük yuvarlak bir delik veya LED, **G1-G5 + Rec**, ortada logo,
  **M1-M4**, **MR**, 4 gösterge LED'i (**NUM, CAP, SCR, WIN**), en sağda basılabilen **ses tekerleği**.
- **Numpad'in üstünde 4 tuş** var. Soldan sağa:
  - **Tekerlek modu:** ses tekerleğinin sesi mi parlaklığı mı değiştireceğini seçer (firmware'de `05 18 18`).
  - Önceki, Oynat/Duraklat, Sonraki: tuş tablosunda tüketici kodları `b6`, `cd`, `b5`.
- Programın klavye resmi üst şeridi de doğruluyor: G1-G5, Rec, logo, M1-M4, MR, 4 küçük gösterge,
  ses tekerleği.
- **Yan LED'ler**: sol ve sağ kenarda ışık şeritleri (çizimde kenar işaretleri, kılavuz madde 6-7).
  - Her yanda 7 RGB LED tek bir saydam ışık yolunu aydınlatıyor: üstte 3 kısa çizgi + 1 çubuk, yan yüzde 10
    pencere. Renkler içeride karışıp geçiş yapıyor (QMK canlı moduyla görüldü).
- **Üst sıra tuşları (G1-MR) ve numpad üstü 4 tuş** tek renkli beyaz LED'li. Efektte parlaklıkları değişince
  renkli gibi görünebiliyor.
- **NUM / CAP / SCR / WIN** göstergeleri tek renk, sadece aç / kapa (ayrı pinler, QMK'da çalışıyor).
- Takılı bilek desteği.
- Tuş başına RGB. Işık her tuşun üst tarafından çıkıyor, bir üst sıraya doğru taşıyor (fotoğraflarda
  F1-F4'teki kırmızılık aslında 1-4 tuşlarının ışığı).
- F1-F12 kapaklarında medya simgeleri var. `0`'ın sağındaki iki tuşta (TR kapakta `*` ve `-`) ▼ / ▲
  simgeleri var: bunlar FN ile efekt hızı tuşları.
- **İki USB fişi.** Biri klavyenin üstündeki tek USB girişi için. Kılavuz bundan hiç söz etmiyor. Windows'ta:
  - Tek bir klavye cihazı var (`0C45:5004`), USB kök hub'ına doğrudan takılı; arada USB hub'ı yok.
  - **Sonuç:** ikinci kablo çipsiz bir uzatma, yani düz bir USB kablosu. Klavyenin girişine takılan
    cihaz, bilgisayara doğrudan takılmış gibi görünür. Ayar komutları sadece `0C45:5004` kablosundan
    gider; ikinci kablonun yazılımla ilgisi yok.
  - **Kayıtlar için:** klavye kablosu başka bir porta takılırsa USBPcap numarası değişebilir. Kayıttan
    önce `pusat liste` ve USBPcap arayüzü yeniden kontrol edilir.

## Klavye üstü (onboard) işlevler

Bunları stok firmware kendi yapıyor, PC'de yazılım gerekmiyor.

| Tuşlar | İşlev |
|---|---|
| FN + ↑ / ↓ | Arka ışık parlaklığı artır / azalt |
| FN + ← | Efekt yönünü değiştir |
| FN + → | Arka ışık rengini değiştir (renk döngüsü) |
| FN + `-` (▲) / `*` (▼) | Efekt hızı artır / azalt, 6 seviye (kılavuz "+" ve "-" diyor: ABD düzeninde `=` ve `-` tuşları) |
| FN + INS / HOME / PGUP / DEL / END / PGDN | Efekt grubu seç; aynı tuşa tekrar basınca grup içinde A → B → C (aşağıdaki tablo) |
| FN + PAUSE | Yan LED modu: dalga, spektrum, nefes, sabit, kapalı |
| FN + SCRLK | Yan LED hızı, 5 seviye |
| FN + Sol WIN | Win tuşu kilidi aç / kapa |
| Ses tekerleğine basma | Tekerlek modu: parlaklık ↔ ses. "Işık açık: parlaklık, ışık kapalı: sistem sesi" |
| FN + F1 … F12 | Medya oynatıcı, Ses −, Ses +, Sessiz, Durdur, Önceki, Oynat/Duraklat, Sonraki, E-posta, Ana sayfa, Hesap makinesi, Ara |
| FN + PRTSC | **Varsayılan ayarlara dön** |
| FN + REC, 5 sn basılı | Tüm G makrolarını sil |
| FN + MR, 5 sn basılı | Tüm M (LED) hafızalarını sil |

Stok programın config dosyalarında yan LED, logo, ses tekerleği ve Win kilidi için **hiçbir ayar yok**;
bunlar sadece klavyeden ayarlanıyor. Firmware'deki karşılıkları (profil bloğunun alanları, `05 xx`
işlevleri): [PROTOKOL.md](PROTOKOL.md).

QMK'daki FN kombinasyonları farklı: [QMK_KURULUM.md](QMK_KURULUM.md) → QMK'dayken.

### Efektler: klavyedeki gruplar ve programdaki adlar

Kılavuz 18 efekt sayıyor, program (`Main.ini [Mode]`) 19. Sayılar `Main.ini`'deki sıra numaraları.

| FN + | A | B | C |
|---|---|---|---|
| INS | The trial of light (4) | Breathing (5) (kılavuzda yanlışlıkla "Briefing") | Normally on / Static (6) |
| HOME | Ripple graff (8) | Pass without trace (7) | Coastal (kılavuzdaki ad; firmware'de efekt `09`) |
| PGUP | Hurricane (13) | Accumulate (14) | Digital Times (15) |
| DEL | Go with the stream (1) | Clouds fly (2) | Winding paths (3) |
| END | Flowers blooming (11) | Snow winter jasmine (10) | Swift action (12) |
| PGDN | Both ways (16) | Surmount (17) | Fast and the Furious (18) |

- FN + HOME döngüsü firmware'de `08 → 07 → 09`: kılavuzdaki "Coastal" = efekt `09` = programdaki
  **"Fast run without trace" / "İz bırakmadan hızlıca koş" (9)**, hareketli bir efekt. Bütün FN listesi:
  [PROTOKOL.md](PROTOKOL.md) → FN katmanı.
- Programdaki **"Sahil / Coastal" (20) bir efekt değil, tuş başına renk modu** (aşağıda M1 bölümü). Adlar
  bu noktada birbirini tutmuyor. Programda 19 numara yok.
- Programın açılır listesindeki sıra: Akışa bırak, Bulutlar uçuyor, Sarmal yollar, Işık denemesi,
  Nefes, Normal açık, İz bırakmadan, Dalgalı, İz bırakmadan hızlıca koş, Kar kış yasemin, Açan çiçekler,
  Hızlı eylem, Kasırga, Birikme, Dijital Zamanlar, **Yükseliş, İki yol** (numaraların tersine:
  17, 16), Hızlı ve Öfkeli, Sahil.
- Programda efekt seçilince Işık (aç/kapa), Parlaklık, Hız ve Renk kontrolleri çıkıyor.

## M1-M4: LED hafıza tuşları

Kılavuza göre M tuşları birer **tuş başına ışık hafızası**. Basınca kayıtlı tuşlar yanıyor, diğerleri
sönük kalıyor.

Varsayılan içerikleri (renk kırmızı):

| Slot | Yanan tuşlar |
|---|---|
| M1 | W, A, S, D, ↑, ↓, ←, → |
| M2 | Esc, Tab, Sol Shift, Sol Ctrl, 1-5, Q, W, E, R, A, S, D, F, G, Boşluk |
| M3 | Esc, `` ` `` (TR: `"`), 1-4, Tab, Q, W, E, P, A, S, D, F, G, V, B, Sol Ctrl, Boşluk |
| M4 | Esc, 1-6, Tab, W, A, S, D, F, L, Z, X, C, V, Sol Ctrl, Boşluk |

Klavyeden kayıt (**MR**): MR'a bir kez bas → NUM/CAP/SCR/WIN yavaş yanıp söner → M1-M4'ten birini seç
(hızlı yanıp söner) → ışığı kaydedilecek tuşlara bas → MR'a bas ya da 30 sn bekle (otomatik kaydeder).
Tuş başına rengin klavyeden nasıl seçildiğini kılavuz söylemiyor.

Tek slotu silme: kılavuzda "REC'e bas → M slotunu seç → MR'a bas" yazıyor. REC muhtemelen MR olmalı;
denenmedi. Türkçe bölümde madde 18'in başı eksik basılmış.

### Stok programla ilişkisi

- **Dört slotun her biri kendi ışığını ayrı ayrı saklıyor** ve bir slot tuş başına farklı renk tutabiliyor.
- Programdaki **"Sahil"** (mod 20) aslında bir efekt değil, **tuş başına renk düzenleyicisi**:
  - Seçilince şu kontroller çıkıyor: Renk, Temel renk, Araç (kalem / silgi) ve şablon kutusu (FPS, MMO,
    MOBA, RTS, CUSTOMIZE1-6). Hız ayarı çıkmıyor.
  - Bunlar `Main.ini`'deki `UMcombox` (自定义模式, "özel mod") ve `USER*` kontrollerine karşılık geliyor.
    Şablonlar `UserDengColor_*.userd` dosyalarında.
  - Program düzeni **sadece M1'e** gönderiyor; M2-M4'ü yalnızca klavyedeki MR dolduruyor.
- Programdaki FPS düzeni: kırmızı Esc, W, A, S, D, Sol Shift, Boşluk; camgöbeği Q, E, Z, X, C, F7; sarı
  Tab, F; yeşil R.
- USB komutu `0x11`. Slot numarası adreste: M*n* = `0x200 × (n − 1)`. Firmware M2-M4'ü de kabul ediyor;
  yazılan renk kalıcı (flash'a gidiyor). Bkz. [PROTOKOL.md](PROTOKOL.md).
- `UserDengColor_*.userd` dosyalarında her mod için **0-132 arası 133 LED indeksi** var (her girdi: R, G, B,
  bayrak): firmware'in LED indeks uzayı. Tuş ↔ indeks eşlemesi: `crates/pusat-core/src/led.rs`.

## G1-G5: donanım makroları

- Makro yoksa G1-G5 = F1-F5. Makro varsa G tuşunun ışığı yanar. (İkisi de firmware'de doğrulandı.
  Makro biçimleri: [PROTOKOL.md](PROTOKOL.md) → Makro biçimleri.)
- Kayıt (**REC**): REC'e bas → göstergeler yavaş yanıp söner → G tuşunu seç (hızlı yanıp söner) →
  tuşlara bas (en fazla 64 tuş veya 30 sn) → REC ile bitir (ya da otomatik biter).
- Tek makroyu silme: REC → G tuşunu seç → hiçbir şeye basmadan REC.

## Yazılım için sonuçlar

- **Kurtarma yolu:** FN + PRTSC stok firmware'de varsayılana döndürüyor. Yazılımdan yazılan tuş atamalarını
  da sıfırlayıp sıfırlamadığı doğrulanmadı; bu yüzden tuş tablosuna (`0x06`) yazma yok. Bkz.
  [GUVENLIK.md](GUVENLIK.md).
- FN ile yapılan değişiklikler (parlaklık, efekt, hız) klavyede oluyor; program klavyenin durumunu ayar
  alanından (`0x05`) okur.
- Arayüzdeki klavye çizimi: tam boy ISO TR 105 tuş + G1-G5, Rec, M1-M4, MR, numpad üstündeki 4 tuş,
  ses tekerleği, yan LED'ler, logo.
