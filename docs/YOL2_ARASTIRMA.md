# Yol 2: QMK'ya Geçiş (Araştırma ve Uygulama)

Stok firmware'in yerine SonixQMK tabanlı bir firmware koymanın teknik temeli: pin haritası, bootloader, stoka
dönüş, yükleme aracı, QMK tanımı ve derleme. Klavyede QMK çalışıyor (`0C45:5104`, firmware sürüm 6). Kurulum
rehberi: [QMK_KURULUM.md](QMK_KURULUM.md). Canlı mod protokolü: [CANLI_MOD.md](CANLI_MOD.md).

Bootloader komutları yalnızca iki ayrı programda var: komut satırı aracı (`pusat bootloader …`) ve QMK
kurulum sihirbazı (`qmk-kurulum.exe`). Arayüz uygulaması bunlara erişemez. Kurallar: [GUVENLIK.md](GUVENLIK.md).

Etiketler: ✅ firmware / veri sayfası / kaynak kod ya da klavyede doğrulandı, ❓ tahmin ya da denenmedi.

## Özet

- **Canlı mod QMK ile mümkün.** Donanım, SonixQMK'nin desteklediği "paylaşımlı matris" yapısının aynısı.
- **Pin haritasının tamamı stok firmware'den çıkarıldı** (tuş matrisi, LED satırları, PWM sütunları, ses
  tekerleği, BOOT pini). Klavyeyi açmadan yapıldı.
- **Bu kart = SonixQMK'deki Redragon K582 tanımı + 1 satır.** Redragon K586'nın stok firmware'i pin
  ayarlarında bununla birebir aynı.
- **Bootloader'a yazılımla girilebiliyor:** stok firmware, SonixQMK'nin "evision" komutunu tanıyor ve flash'a
  dokunmadan ROM bootloader'a atlıyor. QMK'dan raw HID `0x57` ya da FN + Esc ile.
- **Kurtarma:** bootloader ROM'da ve silinemiyor. En kötü durumda BOOT pini (P2.2) GND'ye bağlanıp takılır.
- **Stoka dönüş:** fabrika imajı Monster'ın güncelleme paketinde. Bootloader'ın verdiği sağlama toplamı
  imajla birebir tutuyor (`0x74CC`), yani yüklemeden önce klavyedeki içeriğin bilindiği kanıtlanabilir.
- **Ara yol (stok firmware yaması) da teknik olarak mümkün.** Efektler RAM'deki bir arka tampona çiziliyor.

## Kaynaklar ve yöntem

| Kaynak | İçerik |
|---|---|
| SonixQMK/Mechanical-Keyboard-Database | SN32F240B SVD'si, veri sayfası (`docs/MCU chip/SN32F240B_V1.9_EN.pdf`), 209 stok firmware |
| SonixQMK/qmk_firmware (`sn32_develop`) | `keyboards/redragon/*`, `drivers/led/sn32f2xx.*`, SN32F240B kart dosyaları |
| SonixQMK/SonixFlasherC | Güncel komut satırı yükleyici (C); bootloader protokolü buradan |
| SonixQMK/sonix-flasher | Eski Python yükleyici. README'si "DEPRECATED, potentially dangerous" diyor, kullanılmadı |
| SonixQMK/sonix_dumper | SWD ile flash dökme (lehim + ST-Link gerekir); gerek kalmadı |

Fabrika imajı Unicorn emülatöründe çalıştırıldı. Açılıştaki ve kesmelerdeki bütün çevre birimi yazmaları
kaydedildi, sonra ilgili kod capstone ile okundu. Ardından Ghidra 12.2 ile bütün firmware C'ye çevrildi.
Keil'in `switch` yardımcısını (`0x8AE0`) Ghidra çözemiyor; o fonksiyonlara capstone ile bakıldı. Analiz
betikleri ve çıktıları üreticinin firmware'ini içerdiği için depoda yok.

## Donanım haritası ✅

QMK pin adları: `A` = P0, `B` = P1, `C` = P2, `D` = P3.

### MCU

- SN32F248B: 64 KB flash, **8 KB RAM**. Stok firmware RAM'in ilk ~2,9 KB'ını kullanıyor (SP `0x20000B50`).
- Stok firmware **SWD'yi ve RESET pinini kapatıyor** (`SWDCTRL = 1`, `EXRSTCTRL = 1`). QMK'nin SN32F240B kartı
  da aynısını yapıyor. SWD ile hata ayıklama yok; kurtarma BOOT pini ile.

### Tuş matrisi: 7 satır × 20 sütun

- Tarama `0x2882`'de: sütun LOW sürülür, satırlar okunur. Sonuç `0x20000126[sütun]` = 7 bitlik satır maskesi.
- **Satırlar** (bit sırasıyla): `C15, D11, D10, D9, D8, D7, B5`
- **Sütunlar**: `A0`-`A14`, `B0`-`B4`
- Bu düzen, ayar alanındaki tuş tablosuyla (`sütun × 7 + satır`) ve LED numarasıyla (`satır × 20 + sütun`)
  aynı. Yani [PROTOKOL.md](PROTOKOL.md)'deki tuş tablosu doğrudan QMK matrisi olarak kullanılabilir.
- Diyot yönü `ROW2COL` ✅ (`0x2882`): satırlar önce HIGH'a şarj edilip girişe alınıyor, tek sütun LOW
  sürülüyor, satırlar okunuyor; LOW okunan satır = basılı.

### LED matrisi: 7 satır × 20 sütun × RGB

- **Sütunlar = tuş sütunları** (paylaşımlı matris). CT16B1'in 20 PWM kanalı: PWM0-14 = `A0`-`A14`,
  PWM16-20 = `B0`-`B4` (`PWMENB = 0x1F7FFF`, PWM15 kapalı). Periyot `MR24 = 0xFF` (8 bit).
- **CT16B1 kesmesi (`0x84DA`)** her periyotta bir faz ilerliyor: 21 LED fazı (7 satır × 3 renk), 22.
  fazda tuş taraması. Her fazda bütün RGB pinleri LOW yapılıyor, sadece o fazın pini HIGH.
- **RGB satır pinleri:**

| LED satırı | R | G | B |
|---|---|---|---|
| 0 | `C0` | `C3` | `C1` |
| 1 | `C4` | `C6` | `C5` |
| 2 | `C7` | `C9` | `C8` |
| 3 | `C10` | `C12` | `C11` |
| 4 | `B6` | `B8` | `B7` |
| 5 | `B9` | `B11` | `B10` |
| 6 | `C13` | `C14` | `A15` |

- QMK sürücüsünün beklediği R, B, G sırasıyla:
  `{ C0, C1, C3,  C4, C5, C6,  C7, C8, C9,  C10, C11, C12,  B6, B7, B8,  B9, B10, B11,  C13, A15, C14 }`
- **RAM tamponları:**
  - Ön tampon (kesmenin okuduğu): R `0x200001D6`, G `0x20000262`, B `0x200002EE`, her biri 140 bayt.
  - Arka tampon (efektlerin çizdiği): R `0x2000037A`, G `0x20000406`, B `0x20000492`.
  - `0x58A0`'daki döngü arkayı öne kopyalıyor.

### Diğer

- **Ses tekerleği:** `D3` ve `D4`, dörtlü (quadrature) kodlayıcı; `0x4766`'da yoklanıyor.
- **Üst şerit ışıkları** ✅ (Ghidra):
  - `0x20000008` = üst şerit tuşlarının basılı bit maskesi (bit 0-4 G1-G5, 5 Rec, 6-9 M1-M4, 10 MR;
    `0x4346`).
  - `0x55AA` G tuşunun ışığını yakıyor: makrosu varsa sürekli, yoksa sadece basılıyken (satır 6,
    sütun 0-4). M ışıkları `0x4180` civarında, MR ile kaydedilmiş slot maskesine (profil `+0x18`) bakıyor.
  - Işıklar sadece **kırmızı** tampona yazılıyor (`0x55AA`: `0x200003DA` + 24..29 = LED 120-125).
    Numpad üstü 4 tuş da öyle (`0x5880`): 18, 19, 13 hep 255; 17 (tekerlek modu) moda göre.
- **Tek renkli beyaz LED'ler** ✅ (QMK canlı moduyla): G1-G5, Rec, M1-M4, MR (120-125, 135-139) ve numpad
  üstü 4 tuş (13, 17, 18, 19). Kırmızı kanala bağlı ve beyaz yanıyorlar; yeşil / mavi kanalları hiçbir şey
  yakmıyor. QMK'da rengin en parlak kanalı kırmızıya taşınıyor (sürücü yaması 03 + `k3pro.c`).
- **NUM / CAP / SCR / WIN göstergeleri** ✅ (stok `0x5090`, QMK'da doğrulandı): LED matrisinde değil, ayrı
  pinlerde.
  - `B13` Num Lock, `B14` Caps Lock, `B15` Scroll Lock (bilgisayarın LED baytı `0x20000854`, bit 0-2),
    `B12` Win kilidi (`0x20000000` bit 7).
  - Aktif LOW: `0x2b6c` (BCLR) yakar, `0x2f0c` (BSET) söndürür. Push-pull çıkış (`0x2bc4`, MODE = 1); döngü
    bunu her turda yeniden yapıyor. Uykuda dördü de söndürülüyor (`0x1274`).
  - Sadece aç / kapa: renk ya da parlaklık yok.
- **Yan şeritler** ✅ ışık yolu: 7 LED tek saydam parçayı aydınlatıyor (üstte 3 kısa çizgi + 1 çubuk, yan
  yüzde 10 pencere), renkler içeride karışıp geçiş yapıyor. Arkadan öne sağ `133, 134, 74, 75, 76, 94, 96`,
  sol `126`-`132`.
- **Boş LED kanalları** ✅: 53 (ANSI `\` yeri), 92 (JIS yeri), 111-113, 117. Beyaz yakınca hiçbir yer
  yanmıyor; kart başka düzenlerle ortak.
- **Logo** ✅ yazılımla kontrol edilemiyor: ışıklar kapalıyken de, parlaklık düşükken de hep parlak yeşil.
  Doğrudan güce bağlı ya da firmware'in dokunmadığı ayrı bir devrede.
- **BOOT pini: P2.2** (LQFP64'te pin 3). Stok firmware bunu giriş bırakıyor (`P2 MODE = 0x7FFB`).
- Kalan boş pinler: `D0`-`D2`, `D5`, `D6`, `D12`-`D15` (hepsi giriş). `B12`-`B15` göstergeler (yukarıda).

## Kardeş klavyeler

- **Redragon K586** stok firmware'i (Mechanical-Keyboard-Database, `stockFWs/Redragon/240B/`) açılışta
  **birebir aynı** pin ayarlarını yapıyor: P0 `0xFFFF` / `0x7FFF`, P1 `0xFDF` / `0x1F`, P2 `0x7FFB`,
  `PWMENB 0x1F7FFF`. Kod benzerliği %40, 209 firmware içinde en yüksek (sıradan bir Redragon / Sonix
  firmware'iyle %28-30). SonixQMK'de K586 portu yok.
- **Redragon K582** (SonixQMK'de `keyboards/redragon/k582`) aynı tasarımın 6 satırlık hali:
  - Satır pinleri `C15, D11-D7` aynı; RGB pinlerinin ilk 18'i aynı sırada aynı.
  - K582'de `B5` 21. sütun, burada 7. tuş satırı. K582'de 7. LED satırı (`C13`, `C14`, `A15`) yok.
  - K582 stok firmware'i de RGB pinlerini aynı biçimde sürüyor.
- **Fabrika tuş tabloları (`0xD000`) karşılaştırması** ✅: pin bağlantısı aynı ama bazı tuşların matristeki
  yeri farklı.
  - Ana blok (satır 0-5, sütun 0-13) ve sağdaki ok / numpad bloğu neredeyse aynı. Birkaç medya tuşunun yeri
    farklı.
  - K586'nın 10 makro tuşu var (G1-G10). Tablodaki varsayılan kodları F1-F10. Yerleri: satır 6, sütun 0-4
    ve satır 3-4, sütun 14-16.
  - K3 Pro'da satır 6, sütun 0-4 = G1-G5. Satır 3-4, sütun 14-16 boş; tek istisna, iki klavyede de
    satır 4, sütun 15'teki yukarı ok.
  - M1-M4: K586'da satır 6, sütun 6-9; K3 Pro'da satır 6, sütun 15-18.
  - **Sonuç:** QMK keymap'i K586'dan değil, **K3 Pro'nun fabrika tablosundan** çıkarıldı.
  - K586-PRO'nun `0xD000`'ı tuş tablosu değil; o firmware'in yerleşimi farklı.
- **SonixQMK'deki bütün Sonix klavyeler tarandı** (38 klavye, `keyboard.json` pinleri):
  - En yakınlar Redragon K582, Redragon K556 ve Aukey KM-G12. Üçünde de satırlar `C15, D11-D7`, sütunlar
    `A0-A14, B0-B5`; aynı tasarım ailesi.
  - Hiçbirinde 7. tuş satırı (`B5` satır olarak: G1-G5, Rec, M1-M4, MR) yok.
  - Diyot yönü aile içinde bile farklı: K582 / K556 `ROW2COL`, KM-G12 `COL2ROW`. K3 Pro `ROW2COL`.
- Pusat K3 Pro ile K586 arasındaki OEM bağını doğrulayan bir kaynak bulunamadı. Kanıt, firmware
  karşılaştırması.

## Bootloader

- **ROM bootloader** ayrı bir alanda (`0x1FFF0000`, 3 KB). Kullanıcı flash'ı silinse de duruyor.
  - Donanımdan (BOOT pini) ya da QMK'dan girilince USB'de `0C45:7040` olarak görünür.
  - **Stok firmware'den yazılımla girilince var olan bağlantıyı devralır** ✅. Windows yeniden tanıma
    yapmıyor, cihaz `0C45:5004` olarak kalıyor; klavye çalışmayı bırakıyor. Bootloader komutları arayüz 0
    klavye koleksiyonundan gidiyor.
- **Girmenin yolları:**
  1. **Stoktan, yazılımla** ✅: stok firmware 8 baytlık bir feature report ile `AA 55 A5 5A FF 00 33 CC`
     (`0x5AA555AA`, `0xCC3300FF`) alınca kesmeleri kapatıp `0x1FFF0301`'e atlıyor (`0x1D0C` → `0x164`).
     **Flash'a dokunmuyor.** SonixFlasherC'de `-r evision`.
     - **Sadece arayüz 0'dan kabul ediliyor** ✅ (firmware `0x251E`): SET_REPORT, arayüz 0, rapor türü Feature
       → `0x24E4` → veri aşamasında sihirli dizi kontrolü. Arayüz 1'e giden raporlar (stok ayar protokolü)
       başka yola gidiyor; ayar protokolünü kullanan arayüz uygulaması bu komutu yanlışlıkla tetikleyemez.
     - Arayüz 0'ın rapor tanımında 64 baytlık, rapor numarasız bir Feature raporu var (`0x8B0E`). Sihirli
       dizi bunun ilk 8 baytı, kalanı sıfır. Windows klavyeyi okuma / yazma için kilitliyor ama hidapi
       erişimsiz açıp feature report gönderebiliyor (`HidD_SetFeature`).
     - Sihirli dizi `EP0_OUT` kesmesinde kopyalanıyor (`0x1DD8`), `EP0_IN` (durum aşaması) kesmesinde kontrol
       edilip atlanıyor (`0x1D0C`). `0x164` USB'ye dokunmuyor: `SN_SYS0.IVTM` yazıp `0x1FFF0301`'e atlıyor;
       bu yüzden bağlantı devralınıyor. SonixFlasherC de `-r` sonrası 1 sn bekleyip aynı tanıtıcıdan
       devam ediyor.
     - İkinci bir sabit `0x5AA555AA, 0x013300FF` bir bayrak kuruyor (`0x2000000D`), işlevi ❓.
  2. **QMK'dan** ✅: raw HID `0x57` + aynı sihirli dizi ([CANLI_MOD.md](CANLI_MOD.md)) ya da **FN + Esc**
     (`QK_BOOT`). QMK `bootloader_jump`: RAM'e sihirli değer + sistem sıfırlama; ROM bootloader temiz başlar,
     `7040` olarak görünür. Esc basılıyken USB'yi takmak (bootmagic) da aynı yere gider ❓ (denenmedi).
  3. **Donanımdan**: BOOT (P2.2, pin 3) GND'ye bağlıyken USB'yi tak. Klavyeyi açmak gerekir.
- **Protokol** (SonixFlasherC'den): 64 baytlık feature report, bayt 0 = komut, bayt 1-2 = `AA 55`. Cevap:
  `0x0055AA00 | komut`, `FA FA FA FA`, ardından veri.
  - `0x01` sürüm: bayt 8-9-11 = aile.çip.revizyon (SN32F24xB = 32.3), bayt 14-15 = kod güvenliği
    (`0000`/`FFFF` = CS0, `5A5A` = CS1, `A5A5` = CS2, `55AA` = CS3).
  - `0x05` programla: ofset (u32, bayt 4) + parça sayısı (u32, bayt 8), ardından 64 baytlık ham parçalar
    (her biri bir feature report). Son cevap: bayt 8-9 toplam, bayt 60-63 son parçanın son 4 baytı.
    SN32F240B'de ayrı silme komutu yok.
  - `0x06` sağlama toplamı, `0x07` kullanıcı moduna dön.
- **ISP'de flash okuma komutu yok.** Sadece sağlama toplamı ve kod güvenliği seviyesi okunabiliyor.
  Sağlama toplamı = bütün 64 KB'ın 16 bitlik little-endian kelimelerinin toplamı ✅.
- **Kod güvenliği: CS0** ✅. Kilit yok; yükleme öncesi toptan silme gerekmiyor.
- SN32F248B'de jumploader **gerekmez**; o sadece SN32F26x içindir. İmaj ofset 0'a yazılır.
- **Flash dayanıklılığı** (veri sayfası): sayfa başına **en az 10.000**, tipik 100.000 sil + yaz döngüsü. Sayfa
  64 bayt, yazma 5 ms. Tam yükleme her sayfaya 1 döngü.

## Stoka dönüş ve doğrulama kapısı

- Fabrika imajı: `Upgrade Package.exe` → RCDATA 4000. Sağlama toplamı `0x74CC`, paketteki değerle aynı ✅.
- İmajın ayar alanı (`0xA080`-`0xB07F`) fabrika ayarlarıyla dolu. Kullanılmış bir klavyede farkı sadece bu
  alan (profil ışık blokları, M renkleri vb.).
- **Doğrulama kapısı:** bootloader'da okunan sağlama toplamı, "fabrika kodu + `0x05` ile okunan ayar alanı +
  `0x03` ile okunan başlık" imajının toplamına eşitse, klavyedeki 64 KB'ın tamamı bayt bayt biliniyor
  demektir. Kurulum sihirbazı stoktan QMK'ya geçmeden önce bunu zorunlu tutar; tutmazsa hiçbir şey yazmadan
  bootloader'dan çıkar. Komut satırında `pusat bootloader bilgi` aynı karşılaştırmayı gösterir.
- Dönüş: aynı imaj (fabrika kodu + yedeklenmiş ayarlar) yüklenir; ayarlar da onunla birlikte geri gelir.
  Yedek yoksa fabrika ayarlarıyla açılır.
- SWD ile dökme (`sonix_dumper`) lehim ve ST-Link gerektiriyor; yukarıdaki doğrulama varken gerek yok.

## Yükleme aracı

**SonixFlasherC yerine kendi aracı** (`crates/pusat-cli/src/bootloader.rs`; komut satırında
`pusat bootloader …`, sihirbazda `qmk-kurulum.exe`):
- **HID yolu seçilebiliyor.** SonixFlasherC Windows'ta `hid_open(vid, pid)` ile ilk bulduğu koleksiyonu
  açıyor, yol seçilemiyor. Arayüz 1'e düşerse sihirli dizi stok firmware'in kendi protokolüne gider. Bu araç
  arayüz 0 klavye koleksiyonunu açar ve devralınmış bağlantıyı da bilir.
- **Protokol küçük ve iki bağımsız uygulamada aynı** (SonixFlasherC `flash.c` ve Python sonix-flasher
  `cmd_flash`).
- **Korumalar:**
  - CS komutu hiç yok; çip SN32F24xB ve CS0 değilse durur.
  - Sadece bilinen imajlar yazılır (QMK: SHA-256 listesi; stok: fabrika kodu + yedeklenmiş ayarlar).
    Boyut (64 KB), vektör tablosu ve QMK imajında `0C45:5104` tanımlayıcısı kontrol edilir.
  - Toplam yazmadan önce hesaplanır; yazdıktan sonra hem son cevaptan hem bootloader'ın 64 KB toplamından
    doğrulanır.
  - Yazma başlarken bir iz dosyası oluşur, doğrulanınca silinir. İz varken bootloader'dan çıkılmaz;
    sihirbaz yeniden açılınca yarım kalanı sürdürür.
  - Komut satırında tek kullanımlık onay kodları (imajın içeriğine bağlı), sihirbazda tek onay (KUR / STOK).
    İkisi de günlük tutar.

**Riskler ve önlemler**

| Risk | Sonuç | Önlem |
|---|---|---|
| Yazma yarıda kesilir ya da araç hatası | Flash bozulur. ROM bootloader flash'ı kontrol etmiyor, sadece BOOT pinine bakıyor (veri sayfası). | Yazma sırasında kabloya dokunulmaz; hata olursa klavye **çıkarılmaz** (bootloader ROM'da çalışmaya devam eder) ve yazma yeniden denenir. Sihirbaz 3 kez dener; yazarken Ctrl+C'yi ve konsolda fareyle seçimi (çıktıyı durdurur) kapatır. Prova: stok imajı aynen yeniden yazılarak yazma yolu uçtan uca denendi ✅. |
| QMK açılır ama USB çalışmaz | Yazılımla giriş yok, BOOT pini gerekir | SonixQMK'nin SN32F240B kart dosyaları olgun; tanım sadece matris / LED pinlerini değiştiriyor. Yüklemeden önce imaj kontrolü (vektör tablosu, boyut, USB kimliği). |
| USB çalışır ama tuşlar yanlış | FN + Esc ve bootmagic çalışmayabilir | Raw HID `0x57`: tuşlardan bağımsız bir yazılım yolu. |

İmajın sonu stokla aynı: `0x00` dolgu + `0xFFFC`'de `0xAAAA5555`. Bu işareti SonixQMK `board.c` koyuyor;
ROM'un "geçerli kod" işareti olması muhtemel ❓. Doğrulanmadığı için "hata olursa çıkarma" kuralı geçerli.

## Klavyede doğrulananlar

| | Sonuç |
|---|---|
| Stoktan yazılımla bootloader'a giriş | ✅ anında; bağlantı devralınıyor (`5004` olarak kalıyor) |
| Çip / kod güvenliği | 32.3.0 → SN32F24xB, `0x0000` → CS0 ✅ |
| Flash sağlama toplamı | hesaplananla aynı ✅ (64 KB bayt bayt biliniyor) |
| Bootloader'dan çıkış (`0x07`) | ✅ klavye anında geri geliyor |
| Prova: stok imajını aynen yeniden yazma | ✅ 8,2 sn, doğrulandı; ayar (4096 B) ve başlık (44 B) okumaları önceki yedekle aynı |
| QMK yükleme | ✅ 8,2 sn, toplam doğrulandı; Windows `0C45:5104`'ü tanıdı (MI_00 klavye, MI_01, MI_02) |
| QMK'dan bootloader'a giriş | ✅ raw HID `0x57` ve FN + Esc; ROM `7040` olarak temiz başlıyor |
| QMK'dan stoka dönüş ve stoktan yeniden QMK | ✅ kurulum sihirbazıyla (yedekli ayarlar, doğrulama kapısı) |
| QMK'da tuşlar, FN, tekerlek, göstergeler, efektler | ✅ Türkçe karakterler, numpad, Caps Lock, FN + F3 ses, FN + ↑ ↓ parlaklık; renk sırası (R, B, G) doğru |

- QMK'dayken bootloader'da okunan toplam stokla karşılaştırılamaz: flash = QMK imajı + QMK'nın kendi
  ayarları (efekt, parlaklık), bilinen bir değer yok.
- Her yükleme flash'ın tamamını yazdığı için QMK ayarları ve klavyede kayıtlı tasarımlar varsayılana döner.

## Canlı mod için iki yol

### QMK (seçilen yol)

- RGB Matrix + raw HID. Hazır protokoller (VIA, VialRGB "direct", OpenRGB'nin QMK protokolü, SignalRGB) yerine
  küçük bir kendi protokolü yazıldı: [CANLI_MOD.md](CANLI_MOD.md).
- 140 LED × 3 bayt = 420 bayt. 1000 Hz USB ile saniyede 60 kare. Flash'a yazma yok.
- Kazanılanlar: canlı mod, istenen her tuş ataması / katman / makro, M1-M4 ve G1-G5'e her şey.
- Kaybedilenler: stok 19 efekt (QMK'nın kendi efektleri var), stok FN kombinasyonları, MR / REC ile
  klavyeden kayıt. Gerekenler QMK'da yeniden yazıldı. Yol 1'in protokol katmanı QMK'da geçersiz; arayüz
  ortak.

### Ara yol: stok firmware'e yama (yapılmadı)

- Efektler arka tampona çiziyor, `0x58A0` öne kopyalıyor. Canlı mod için:
  1. Arka tampona (ya da ayrı bir RAM tamponuna) yazan yeni bir USB komutu (`0x12`)
  2. "Canlı" bayrağı açıkken efekt çizimini atlayan bir kanca
- Yer var: RAM'de ~5 KB boş. Kodda `0x9DBE`-`0x9FFF` arası 578 bayt sıfırla dolu; gerçekten boş olduğu
  doğrulanmalı ❓.
- Komut tablosu (`0x20B0`, 18 kollu Keil `switch`) genişletilmeli ya da hata kolu yönlendirilmeli.
- Artısı: stok özelliklerin hepsi kalır. Eksisi: elle Thumb yaması, yükleme riski QMK ile aynı, SWD kapalı
  olduğu için hata ayıklamak zor.

| | QMK | Stok yaması |
|---|---|---|
| Canlı mod | ✅ | ✅ elle yazılır |
| Stok efektler, FN, MR / REC | ❌ yeniden yazılır | ✅ aynen kalır |
| Tuş atama / makro esnekliği | ✅ sınırsız | stok kadar |
| İş miktarı | tanım + keymap + kendi özellikler | küçük ama hassas makine kodu işi |
| Hata ayıklama | kaynak kod var | zor |
| Yükleme / kurtarma | aynı (bootloader ROM'da) | aynı |

## QMK tanımı ve derleme ✅

### Derleme ortamı (WSL Ubuntu 24.04, root gerekmez)

- `tools/yol2/wsl_kur.sh`: `~/pusat-qmk/` altına kurar. Tekrar çalıştırılabilir.
  - Arm GNU araç zinciri 13.3.rel1 (resmi, `sha256asc` ile doğrulanır).
  - SonixQMK `sn32_develop` (`c9f3803`), alt modüller: chibios, chibios-contrib, printf, lufa.
  - Python ortamı `--without-pip` kurulup paketler sistemin pip'iyle yüklenir (Ubuntu'da `python3-venv` yok).
- `tools/yol2/wsl_derle.sh [klavye keymap]`: tanımı QMK ağacına kopyalar, yamaları uygular, temiz derler.
  Çıktı `re/yol2/derleme/<ad>.bin`. **Sadece derler, hiçbir şey yüklemez.**
- `tools/yol2/wsl_ram.sh <ad>`: RAM bölümleri ve en büyük RAM sembolleri.
- Ortam testi: SonixQMK'nin kendi `redragon/k582` tanımı sorunsuz derleniyor.

### Tanım (`qmk/keyboards/pusat/k3pro/`)

- `keyboard.json` ve `katmanlar.h` **üretilir**: `py -I tools/yol2/qmk_tanim_uret.py`. Kaynak fabrika tuş
  tablosu (`0xD000`) + elle yazılmış fiziksel yerleşim (ISO TR Q, 120 tuş).
- **LED numarası = stok numarası** (satır × 20 + sütun). 140 kanal: tuşlar, 14 yan LED (QMK bayrağı
  "underglow"), 6 boş kanal (bayrak "gösterge"; numara düzeni bozulmasın diye yerleşimde duruyorlar).
- Göstergeler `keyboard.json` → `indicators` (B13 / B14 / B15, aktif LOW); Win kilidi `k3pro.c`'de (B12).
- Tuşlar stokla aynı. G1-G5 = F13-F17, Rec = F18 (bilgisayarda atanabilsin diye). M1-M4 ve MR klavyede
  kayıtlı 5 tasarımı seçer. ISO'da olmayan iki yer ((2,13) ANSI `\`, (4,12) JIS) yerleşimde yok, ızgarada
  duruyor.
- **FN katmanı** stoka yakın: F1-F12 medya, ↑ ↓ parlaklık, ← → efekt, `*` / `-` hız, Ins ışık aç / kapa,
  Home / End renk, PgUp / PgDn doygunluk, Pause yan LED modu, sol Win kilidi, PrtSc varsayılan ayarlar
  (`EE_CLR`). Yeni: **FN + Esc bootloader** (`QK_BOOT`), FN + Rec LED testi. Numpad üstü ilk tuş tekerlek
  modu (ses ↔ parlaklık); FN basılıyken tekerlek hep parlaklık.
- **Kurtarma yolları:** FN + Esc; raw HID `0x57`; Esc basılıyken USB'yi takmak (bootmagic). Hepsi ROM
  bootloader'a (`0x1FFF0301`, stokla aynı adres) atlar.
- Tekerlek `D3` / `D4`, çözünürlük 2 (stok `0x4764` her 2 geçişte bir olay sayıyor; stoktaki "ses +" dizisi
  QMK'de clockwise).
- USB `0C45:5104` (stok `5004`; program hangi firmware'in takılı olduğunu PID'den anlar).

### Stoktan farklı yapılması gereken ayarlar

- **PWM sütunlarda** (`SN32F2XX_PWM_DIRECTION COL2ROW`). K582 PWM'i satır pinlerine veriyor; burada 21 satır
  pini var ve `A15` ile `C7`, `C14` ile `B6` aynı PWM kanalına düşüyor (kanal = (port × 16 + pin) % 24).
  Stok firmware de PWM'i sütunlarda kullanıyor (`PWMENB 0x1F7FFF`).
- **Polarite stokla aynı**: sütunlar aktif LOW (stok `PWMCTRL = 0` = PWM mod 1; ChibiOS'ta
  `PWM_OUTPUT_ACTIVE_LOW` = mod 1), satırlar aktif HIGH. Bunlar sürücünün varsayılanları.
- **RAM (8 KB):** 140 LED'le varsayılan ayarlar sığmadı. Çözüm:
  - EEPROM önbelleği 1 KB → 256 bayt (`WEAR_LEVELING_LOGICAL_SIZE`). Flash'taki yedek alan 1 KB.
    Son flash sayfası (stokta da QMK'da da `0xFFFC` = `55 55 AA AA` işareti) EEPROM'a dahil değil.
  - Kendi `rand()`: newlib'inki `assert` → `fprintf` ile bütün stdio'yu çekiyordu (~400 bayt).
  - Kendi tamponu olan `pixel_flow` ve `pixel_fractal` animasyonları çıkarıldı (490 bayt).
- **Flash aşınması:** FN ile ışık ayarları ve tekerlek önce RAM'de değişir, 3 sn boşta kalınca tek seferde
  yazılır (QMK normalde her adımda yazıyor). Canlı mod flash'a hiç yazmaz.

### Sürücü yamaları (`qmk/yamalar/`, `wsl_derle.sh` ad sırasıyla uygular)

| Yama | Ne yapar |
|---|---|
| `01_sn32f2xx_satir_tarama` | Diyot ROW2COL + PWM COL2ROW kombinasyonu SonixQMK'de hiç kullanılmamış. Kullanılmayan statik değişken `-Werror`'la derlemeyi durduruyor; tarama döngüsü her sütunda yanlış sütunu okuyor (`current_key` yerine `col_index`) |
| `02_sn32f2xx_yesil_hayalet` | Canlı mod LED eşlemesinde görülen iki hata (aşağıda) |
| `03_sn32f2xx_renk_kancasi` | `sn32f2xx_renk_kb()`: klavye kodu rengi sürücüye girmeden değiştirebilir (beyaz LED'ler) |

Yama 02'nin düzelttiği hatalar:
1. **Yeşil:** satır pinini açma kararı `current_key_row` ile veriliyor. Ama donanım PWM'inde değerler bir faz
   önce yükleniyor ve G fazında `current_key_row` çoktan bir sonraki satır. Bir satırın yeşili ancak alt
   satırda yanan bir LED varsa yanıyordu. Klavye tamamen yanınca görünmüyor, tek tük LED yakınca yeşil yok.
2. **Hayalet:** 255 doluluk periyottan uzun (MR24 = 254, TC 0..254), eşleşme hiç olmuyor ve çıkış periyot
   sonunda hâlâ aktif. Kesmede yeni satır pini, sayaç sarılmadan (`pwm_lld_change_counter(UINT16_MAX)`) önce
   açıldığı için, önceki fazda tam yanan sütunlar yeni satırda sönük yanıyordu. Örnek: üst sıra beyazken
   Esc-F5'te sönük kırmızı. Çözüm: doluluk en fazla 253 (gözle fark yok).

### Firmware sürümleri (`pusat` keymap)

| Sürüm | İçerik | Kod | Toplam |
|---|---|---|---|
| 1 | ilk sürüm: tuşlar, FN, canlı mod (raw HID) | 44 590 B | `0x0F99` |
| 2 | + yama 02 | 44 634 B | `0x70A4` |
| 3 | + göstergeler (B12-B15), beyaz LED'ler (yama 03) | 44 882 B | `0xFE74` |
| 4 | + protokol 2: 5 tasarım (M1-M4, MR), efekt komutları, parlaklık tasarım / canlı modu da ölçekler | 48 706 B | `0x5053` |
| 5 | M ışıkları tasarımın parçası, FN ipucu ışıkları, ışık zaman aşımı (varsayılan 30 dk), `0x5D` AKTIF | 48 970 B | `0x743E` |
| 6 (yayındaki) | FN ipucunda FN tuşu beyaz | 48 986 B | `0x294D` |

`default` keymap (stok düzeni + FN, canlı mod yok): 42 830 B, 1396 B boş RAM. `pusat` keymap'te boş RAM
(`.heap`) 268 B; yığınlar (768 + 1536 B) ayrıca ayrılmış. İmajlar 64 KB'a doldurulur. Derleme tekrarlanabilir
(temiz derleme aynı SHA-256'yı veriyor). Yayındaki imajın SHA-256'sı kurulum sihirbazının listesinde
(`crates/pusat-cli/src/kurulum.rs` → `BILINEN_QMK`).

## Açık sorular

- Ses tekerleğine basma nereye bağlı?
- BOOT pininin kart üzerindeki yeri; test noktası var mı?
- `0x013300FF` bayrağının (`0x2000000D`) işlevi.
- `0xFFFC`'deki `0xAAAA5555` işaretinin ROM için anlamı.
- Bootmagic (Esc basılıyken takmak) denenmedi.
