# Protokol

Stok firmware'in (`0C45:5004`) USB protokolü. Kaynaklar: USBPcap kayıtları (`07_renk`, `08_tus_rengi`;
tuş vuruşları içerdiği için depoda yok), OpenRGB kaynak kodu (aşağıda), `pusat` aracıyla yapılan okumalar
ve fabrika firmware'inin analizi. Kayıtları okumak için:
`py -I tools/pcap_ozet.py <kayıt>.pcapng [--isaret hex=etiket,...] [--tum]`

Etiketler:
- ✅ = bizim kayıtta ya da kendi okumamızda görüldü
- 🔶 = OpenRGB'de var, bizim klavyede doğrulanmadı
- ❓ = tahmin

## Taşıma

- **Klavyeye giden:** HID `SET_REPORT` kontrol isteği (bRequest `0x09`) ✅
  - `wValue = 0x0204`: Output raporu, **Report ID 4**.
  - `wIndex = 1`: **arayüz 1** (`MI_01`).
  - Veri **64 bayt**; ilk bayt `0x04`.
- **Cevap:** Komut paketlerinin aynısı, arayüz 1'in interrupt IN endpoint'inden (`0x82`) 2-15 ms
  içinde geri geliyor (yankı = onay) ✅. Okuma komutlarında (`0x03`, `0x05`) yankının veri kısmı
  okunan bilgiyle dolu geliyor ✅.
- **Klavyenin kendiliğinden gönderdiği olay:** M1'e basınca aynı endpoint'ten 3 baytlık `03 01 04`
  geldi ✅. Program buna "yetenekleri ve ayarları yeniden oku" diye cevap verdi (`0x03` + `0x05`).
  M2-M4, G tuşları ve FN değişikliklerinde ne geldiği kaydedilmedi.
- Orijinal program `WriteFile` / `ReadFile` kullanıyor. Interrupt OUT endpoint'i olmadığı için Windows
  `WriteFile`'ı `SET_REPORT`'a çeviriyor. Yeni yazılımda `hidapi`'nin `hid_write` (ilk bayt 0x04) ve
  `hid_read` fonksiyonları aynı işi görür. OpenRGB de böyle yapıyor; arayüz 1, UsagePage `0xFF1C`.

## Paket biçimi (64 bayt)

| Bayt | Anlam | |
|---|---|---|
| 0 | `0x04` rapor kimliği | ✅ |
| 1-2 | Sağlama toplamı: bayt 3..63'ün toplamı, 16 bit, little-endian | ✅ (her pakette doğru) |
| 3 | Komut | ✅ |
| 4 | Veri uzunluğu | ✅ |
| 5-6 | Adres, 16 bit little-endian | ✅ (`0x11`'de 0x017a gibi iki baytlık adresler görüldü) |
| 7 | İstekte `00`. Cevapta hata kodu (OpenRGB V2'ye göre; bizde hep `00` geldi) | ✅ |
| 8-63 | Veri, en fazla 0x38 (56) bayt | ✅ |

## Komutlar

| Komut | Anlam | | Flash? |
|---|---|---|---|
| `0x01` | Başlat (her işlemin başında) | ✅ | ? |
| `0x02` | Bitir (her işlemin sonunda) | ✅ | hayır: sadece bir bayrağı temizliyor (firmware analizi) |
| `0x03` | Yetenekleri oku (uzunluk 0x2c) | ✅ program kullanıyor | hayır (okuma) |
| `0x05` | Ayar alanını oku | ✅ program kullanıyor | hayır (okuma) |
| `0x06` | Ayar alanına yaz | ✅ | ⚠️ ❓ |
| `0x10` | Özel renk tamponunu oku | ✅ bizim okumamız (program kullanmıyor) | hayır (okuma) |
| `0x11` | M1-M4 renk setine yaz (adres `0x200 × (M−1)` + LED × 3) | ✅ M2'de denendi | ⚠️ **EVET** ✅. `0x02` olmadan da kalıcı. Saniyede birçok kez gönderilmez |
| `0x12` / `0x13` | Dinamik (canlı) renk gönder / bitir | ❌ **bizim firmware'de yok** (firmware analizi; sadece OpenRGB V2'de) | |

- **Orijinal program:** her işlemi `0x01` → bir ya da birkaç komut → `0x02` biçiminde yapıyor.
- **Okumalar sarmadan da çalışıyor** ✅ (`pusat` aracı). `0x03`, `0x05` ve `0x10` tek
  başına gönderildi ve doğru cevap geldi. Okumalar sarılmıyor.

## Yetenekler (`0x03`)

Klavyenin cevabı:
`55 aa ff 02 45 0c 04 50 00 01 00 38 00 00 00 00` + efekt listesi
`01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f 11 10 12 14`.

| Bayt | Değer | Anlam |
|---|---|---|
| 0-1 | `55 aa` | İmza ❓ |
| 2-3 | `ff 02` | ? |
| 4-5 | `45 0c` | VID `0x0C45` (little-endian) ✅ |
| 6-7 | `04 50` | PID `0x5004` ✅ |
| 8-9 | `00 01` | Sürüm `0x0100` = 1.00. USB `bcdDevice` ile aynı ✅ |
| 10-11 | `00 38` | ? (`0x38` = paket başına en fazla veri olabilir ❓) |
| 16- | efekt listesi | `00` ile bitiyor |

- Program açılır listeyi bu sırayla dolduruyor. Listede Yükseliş (0x11) bu yüzden İki yol'dan (0x10)
  önce geliyor ✅.

## Ayar alanı (`0x05` oku / `0x06` yaz)

`0x06`'daki "parametre" aslında bu alandaki adres. Program alanı 0x38 baytlık parçalarla, 0x00, 0x2a
ve 0x54 adreslerinden okudu ✅.

**Alanın tamamı okundu** ✅ (`0x000`-`0xFFF`). Klavye hiçbir
adreste hata vermedi. Alan, klavyenin bütün ayar hafızası (flash görüntüsü ❓) gibi görünüyor:

| Adres | Boy | İçerik |
|---|---|---|
| `0x000`-`0x029` | 0x2a | Profil 1 ışık bloğu ✅ |
| `0x02a`-`0x053` | 0x2a | Profil 2 ışık bloğu ✅ (yapı aynı; "profil" adı ❓) |
| `0x054`-`0x07d` | 0x2a | Profil 3 ışık bloğu ✅ |
| `0x080`-`0x223` | 0x1a4 | **Profil 1 tuş tablosu** ✅ (aşağıda) |
| `0x280`-`0x423` | 0x1a4 | Profil 2 tuş tablosu ✅ (okunan klavyede 1 ile aynı) |
| `0x480`-`0x623` | 0x1a4 | Profil 3 tuş tablosu ✅ (okunan klavyede 1 ile aynı) |
| `0x680`-`0x82f` | 0x1b0 | **M1 renk seti** ✅ (`0x10` adres `0x000` ile bayt bayt aynı) |
| `0x880`-`0xa2f` | 0x1b0 | M2 renk seti ✅ (`0x10` `0x200`) |
| `0xa80`-`0xc2f` | 0x1b0 | M3 renk seti ✅ (`0x10` `0x400`) |
| `0xc80`-`0xe2f` | 0x1b0 | M4 renk seti ✅ (`0x10` `0x600`) |
| arada kalanlar, `0xe80`- | | hep `00` |

- **Adım:** her şey 0x200 (512) arayla dizilmiş.
- **`0x10` adresi = `0x05` adresi − `0x680`** ✅.
- **G1-G5 makroları bu alanda yok:** Rec makroları flash `0xCB00`'da, yazılım makroları `0xAF00`'da (aşağıda
  Makro biçimleri).

Blok içindeki adresler:

| + | Anlam | Profil 1'de okunan | Profil 2-3'te |
|---|---|---|---|
| 0 | Efekt | `14` (özel) ✅ | `06` |
| 1 | Parlaklık **0-5** ✅ (FN + ↑ / ↓, firmware `05 09` / `05 0A`; 5 en parlak) | `05` | `05` |
| 2 | Hız **0-5** ✅, 0 en hızlı (`05 0B` / `05 0C`) | `03` | `03` |
| 3 | Yön: `00` ya da `FF` ✅ (FN + ← çeviriyor, `05 0E`) | `00` | `00` |
| 4 | Çok renk: `00` tek renk, `FF` gökkuşağı ✅ | `00` | `ff` |
| 5-7 | Efekt rengi R G B ✅ | `aa bb cc` (`07_renk`'teki son renk) | `ff ff ff` |
| 8 | **Renk sırası** 0-7 ✅: FN + → bunu artırıp +5-7'ye `0x99C2` paletinden renk yazıyor (kırmızı, turuncu `ff6000`, sarı, yeşil, camgöbeği, mavi, mor `8000ff`, beyaz); 7'den sonra +4 = `FF` (gökkuşağı), sonra başa döner (`05 0D`, firmware `0x7856`) | `08` | `08` |
| 17 (`0x11`) | Yükseliş (`0x11`) efektinin rengi 0-3 ✅ (bu efektte FN + → bunu çeviriyor) | | |
| 19 (`0x13`) | G makrosu olan G tuşu sayısı; firmware her açılışta hesaplıyor ✅ | | |
| 20 (`0x14`) | **Yan LED modu** ✅ 1 dalga, 2 spektrum, 3 nefes, 4 sabit, 5 kapalı (FN + PAUSE, `05 1D`) | `01` | `01` |
| 21 (`0x15`) | **Yan LED hızı** 0-4 ✅ (FN + SCRLK, `05 1E`) | | |
| 22 (`0x16`) | **Yan LED sabit rengi** 0-7 ✅ (mod 4'teyken FN + PAUSE bunu artırıyor; 8. basışta mod 5) | | |
| 24 (`0x18`) | Klavyede MR ile kaydedilmiş M slotlarının bit maskesi ✅ (bit N = M*N+1*). M tuşunun ışığı buna bakıyor. `0x11` ile yazınca değişmiyor | | |
| 18 (`0x12`) | **Tekerlek modu**: 1 = tekerlek parlaklığı değiştirir, 0 = ses (firmware `0x4812`) ✅ | `00` | `00` |
| 23 (`0x17`) | **Seçili M tuşu** ✅ (0 = M1 … 3 = M4). M tuşu işleyicisi (`0x3CB0`) bunu yazıp efekti `0x14`'e geçiriyor. M2'ye basınca `00` → `01` oluyor; çıkar-tak sonrası kalıyor | `00` / `01` | `00` |

Profil 1'e yazılanlar ✅:
- efekt: adres `00`, değer `06` = Normal açık
- renk türü: adres `04`, değer `00`
- renk: adres `05-07`, değerler `ff 00 00` / `11 22 33` / `aa bb cc`

⚠️ Bu alan tuş atamalarını da içeriyor. `0x06` ile yanlış adrese yazmak tuşları bozabilir. Sadece kayıtta
görülen adreslere yazılır.

### Tuş tablosu (`0x080`, profil başına)

- **Düzen:** 20 sütun × 7 satır, **sütun sütun** dizilmiş; her tuş 3 bayt. Kaydın adresi =
  `0x80 + (sütun × 7 + satır) × 3` ✅.
- **Izgara, LED ızgarasıyla aynı:** LED no = satır × 20 + sütun ✅ (Boşluk 103, Sol Ctrl 100, G 65
  ikisinde de aynı yerde).
- **Fiziksel konumla birebir değil:** numpad'in 4. sütunu (KP−, KP+, KP Enter) ve 4. medya tuşu boş
  kalan yerlere yerleştirilmiş.

Kayıt türleri:

| Bayt | Anlam | |
|---|---|---|
| `02 02 xx` | Normal tuş, HID kullanım kodu `xx` | ✅ |
| `02 01 xx` | Değiştirici tuş, bit maskesi: 01 LCtrl, 02 LShift, 04 LAlt, 08 LWin, 10 RCtrl, 40 RAlt | ✅ |
| `02 00 00` | Boş (bu yerde tuş yok) | ✅ |
| `03 xx 00` | Medya (tüketici) kodu: `b5` Sonraki, `b6` Önceki, `cd` Oynat/Duraklat | ✅ |
| `0d a2 0N` | G*N* tuşu (N = 1-5). Makrosu yoksa F*N* gönderiyor (HID `0x39 + N`) | ✅ |
| `05 01 NN` | Yazılım makrosu *NN*'yi çal (`0xAF00` deposu, aşağıda) | ✅ firmware |
| `05 1A 0N` | Klavyede Rec ile kaydedilmiş makro *N*'yi çal. Rec bitince firmware G tuşunun kaydını bununla değiştiriyor | ✅ firmware |
| `04 xx yy` | 2 baytlık ayrı bir rapor gönderiyor (sistem / güç tuşu olabilir ❓, `0x4284`) | ❓ |
| `05 0f 0N` | M*(N+1)* ışık hafızası tuşu (N = 0-3) | ✅ |
| `05 02 02` | **FN** ✅ (alt sıra, RAlt ile Menü arası). FN katmanı program flash'ında, aşağıda. ⚠️ **Bu tuş asla başka bir şeye atanmaz**: FN + PRTSC kurtarması ona bağlı | ✅ firmware |
| `05 18 18` | **Tekerlek modu anahtarı** (parlaklık ↔ ses): profil `+0x12`'yi 0 ↔ 1 yapıyor (firmware `0x409C`). Matriste satır 0 sütun 17 = numpad üstündeki ilk tuş | ✅ |
| `05 19 00` | **Rec** ✅ (üst şerit, G5'ten sonra): klavyede makro kaydı | ✅ firmware |
| `05 25 00` | **MR** ✅ (üst şerit, M4'ten sonra): klavyede M slotu kaydı | ✅ firmware |

Okunan tablo (profil 1; TR Q kapak yazıları parantez içinde):

| Satır \ Sütun | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | Esc | F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12 | Sonraki | PrtSc | ScrLk | Pause | `05 18 18` | Önceki | Oynat |
| 1 | `` ` `` (") | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 0 | - (*) | = (-) | Bksp | Ins | Home | PgUp | NumLk | KP/ | KP* |
| 2 | Tab | Q | W | E | R | T | Y | U | I | O | P | [ (Ğ) | ] (Ü) | `0x31` | Del | End | PgDn | KP7 | KP8 | KP9 |
| 3 | Caps | A | S | D | F | G | H | J | K | L | ; (Ş) | ' (İ) | `0x31` (,) | Enter | · | · | · | KP4 | KP5 | KP6 |
| 4 | LShift | < (ISO) | Z | X | C | V | B | N | M | , (Ö) | . (Ç) | / (.) | `0x87` (JIS) | RShift | · | ↑ | · | KP1 | KP2 | KP3 |
| 5 | LCtrl | LWin | LAlt | Boşluk | RAlt | `05 02 02` | Menü | KP− | RCtrl | KP Enter | KP+ | · | · | · | ← | ↓ | → | · | KP0 | KP. |
| 6 | G1 | G2 | G3 | G4 | G5 | `05 19 00` | · | · | · | · | · | · | · | · | · | M1 | M2 | M3 | M4 | `05 25 00` |

- Satır 2 sütun 13 (`0x31`) ve satır 4 sütun 12 (`0x87`) ISO klavyede fiziksel olarak yok gibi. ANSI /
  JIS için ayrılmış yerler olabilir ❓.
- Ses tekerleği tabloda yok. Ayrı işleniyor olmalı ❓.
- Bu tablo tuş atama özelliğinin temeli. Yazma (`0x06`) **hiç denenmedi**.

### Efekt numaraları

Program (`Main.ini`) ve OpenRGB'de numaralar aynı; tek fark 0x0A-0x0C'nin adları. OpenRGB'ye göre 0A Swift
action, 0B Flowers blooming, 0C Snow winter jasmine; `Main.ini`'ye göre 0A Snow winter jasmine, 0B Flowers
blooming, 0C Swift action. Firmware'deki FN + END döngüsü (`0B → 0A → 0C`) ve kılavuzun END sırası (A Flowers,
B Snow, C Swift) **`Main.ini`'nin doğru** olduğunu gösteriyor ✅.

| No | Program (TR) | OpenRGB |
|---|---|---|
| 01 | Akışa bırak | Color wave short |
| 02 | Bulutlar uçuyor | Color wave long |
| 03 | Sarmal yollar | Color wheel |
| 04 | Işık denemesi | Spectrum cycle |
| 05 | Nefes | Breathing |
| 06 | Normal açık ✅ | Static |
| 07 | İz bırakmadan | Reactive |
| 08 | Dalgalı | Reactive ripple |
| 09 | İz bırakmadan hızlıca koş | Reactive line |
| 0A | Kar kış yasemin | Starlight fast |
| 0B | Açan çiçekler | Blooming |
| 0C | Hızlı eylem | Rainbow wave vertical |
| 0D | Kasırga | Hurricane |
| 0E | Birikme | Accumulate |
| 0F | Dijital Zamanlar | Starlight slow |
| 10 | İki yol | Visor |
| 11 | Yükseliş | Surmount |
| 12 | Hızlı ve Öfkeli | Rainbow wave circle |
| **14** | **Sahil** = tuş başına renk ✅ | Custom (OpenRGB yorumu da `"Coastal"`) |

Diğer OpenRGB parametreleri 🔶:
- `0x0F` USB yoklama hızı: 0 = 125, 1 = 250, 2 = 500, 3 = 1000 Hz
- `0x11` Surmount rengi: 1 kırmızı, 2 sarı, 3 yeşil, 4 mavi
- Hız: 0 en hızlı … 5 en yavaş

## Tuş başına renk tamponu (`0x11`)

- **LED başına 3 bayt (R, G, B), adres = LED no × 3** ✅
- **Tam yazma:** 54'er baytlık 8 paket, adresler 0x000-0x17a. Toplam 432 bayt = **144 LED yeri** ✅.
  OpenRGB V1 126 LED (378 bayt, 7 paket) gönderiyor; bizim klavye daha büyük.
- **Tek tuş yazma:** her fırça tıklamasında sadece o tuşun 3 baytı gidiyor (`11 03 <adres>`) ve
  klavyede **anında** görünüyor ✅. Her tıklama ayrı bir `01 … 02` işlemi.
- Program tam yazmayı şablon yüklenince ve en sonda (Uygula/Tamam) yapıyor ✅.
- Bu tampon **M1**'in içeriği: orijinal program sadece M1'e yazıyor; M1'e basınca görüntü değişmiyor ✅.

### LED numaraları: **satır × 20 + sütun**

- **Izgara, tuş tablosuyla aynı** ✅. Bir tuşun LED numarası, yukarıdaki tuş tablosunda bulunduğu
  satır ve sütundan hesaplanır.
- **Doğrudan doğrulananlar:**
  - FPS şablonu ve Esc / A düzenlemeleri (kayıt `08`): Esc 0, F7 7, Tab 40, Q-R 41-44, A-F 61-64,
    LShift 80, Z-C 82-84, Boşluk 103.
  - M2-M4 fabrika şablonları (`0x10` okuması, kılavuz listeleriyle birebir): `` ` `` 20, 1-6 21-26,
    P 50, G 65, L 69, V 85, B 86, LCtrl 100.
- **Firmware'in çizdiği alan 7 × 20 = 140 kanal (0-139)** ✅. MCU'nun boşta kalan bütün pinleri giriş,
  yani klavyedeki bütün ışıklar bu 140 kanalın içinde olmalı. `0x11` setinde 140-143 kullanılmıyor.
- **Üst şerit** ✅: G1-G5 = 120-124, Rec = 125, M1-M4 = 135-138, MR = 139.
  - Firmware bunlara sadece kırmızı düzlemde yazıyor: G ışığı makro varsa, M ışığı slot doluysa ya da
    tuş basılıyken yanıyor.
- **Yan LED'ler: 14 kanal** ✅ (firmware `0x58C4`, liste `0x90FC`): 126-134 (satır 6, sütun 6-14), 74-76
  (satır 3, sütun 14-16) ve 94, 96 (satır 4, sütun 14 ve 16). Son 5'i ok tuşlarının üstündeki boş yerler.
  - Firmware bunları çiftler halinde sürüyor: (126, 133), (127, 134), (128, 74), (129, 75), (130, 76),
    (131, 94), (132, 96). Her yanda 7 LED (QMK canlı moduyla doğrulandı).
  - Stok firmware hepsine aynı rengi veriyor. Profil `+0x14` / `+0x15` / `+0x16` ile 5 mod, 5 hız ve
    8 renk seçilebiliyor.
- **QMK canlı moduyla LED'ler tek tek yakılarak bulunanlar** (ayrıntı [YOL2_ARASTIRMA.md](YOL2_ARASTIRMA.md)
  → Donanım haritası):
  - Boş kanallar (LED takılmamış): 53, 92, 111, 112, 113, 117.
  - Firmware'in her karede kırmızısını sabit `FF` yaptığı kanallar 13, 17, 18, 19 (17 bir bayrağa bağlı):
    numpad üstündeki 4 tuşun tek renkli beyaz LED'leri (kırmızı kanala bağlı).
  - NUM / CAPS / SCR / WIN göstergeleri matriste değil, ayrı pinlerde (B12-B15). Logo kontrol edilemiyor.

## M1-M4 renk setleri ✅

- **Adres:** M*n* = `0x10` / `0x11` adresi `0x200 × (n − 1)`. Her set 432 bayt (144 LED); 512 baytlık
  yerin son 80 baytı boş.
- **Doğrulama (`0x10` okuması):**
  - `0x000`: M1, orijinal programdan yazılmış FPS şablonu (kayıttaki deneme renkleriyle: Esc = `11 22 33`,
    A = `aa bb cc`).
  - `0x200`, `0x400`, `0x600`: kırmızı (`ff 00 00`) 19 / 20 / 20 tuş. Kılavuzdaki M2 / M3 / M4
    varsayılan listeleriyle **birebir** aynı.
- `0x800` ve ötesi: sıfır döndü, hata vermedi.
- **M2-M4'e yazma çalışıyor** ✅ (`pusat tus-renk`):
  - Gönderilen: `01` → `11 03 00 02 00 00 00 ff` (M2, Esc = mavi) → `02`. Orijinal programın M1'e
    yazdığı sıranın aynısı.
  - Klavye kabul etti; geri okuma tuttu.
  - Değişen tek şey M2'deki Esc'in 3 baytı. M1, M3, M4 ve profil blokları aynı kaldı. `0x05`
    alanındaki M2 kopyası (`0x880`) de güncellendi.
  - M2'ye basınca Esc mavi yandı, M1 değişmedi.
  - **Kalıcı:** klavye çıkarılıp takılınca Esc hâlâ maviydi.
  - Sonra Esc kırmızıya döndürüldü; dört set testten önceki dökümle bayt bayt aynı.
- **Kalıcı kaydı `0x11`'in kendisi yapıyor** ✅ (`pusat tus-renk --bitirme`):
  - Gönderilen: `01` → `11` (M2 Esc = yeşil). **`02` gönderilmedi.**
  - Klavye yazmadan 40 sn sonra çıkarılıp takıldı (Windows `LastArrivalDate` ile doğrulandı).
  - Esc hâlâ yeşildi: hem gözle hem `0x10` / `0x05` okumasıyla.
  - Sonra normal sırayla kırmızıya döndürüldü. Dört set en baştaki dökümle bayt bayt aynı.
- **Sonuç: `0x11` flash'a yazıyor** (hemen ya da kısa bir gecikmeyle; ayırt edilemedi).
  - Canlı efektler (oyun, müzik) için **kullanılmaz**.
  - Stok firmware'de RAM'e yazan bir yol yok (aşağıda Firmware analizi); canlı mod QMK ile geldi
    ([CANLI_MOD.md](CANLI_MOD.md)).
  - `0x02` sadece bir bayrağı temizliyor (aşağıda); orijinal program gibi gönderilmeye devam ediliyor.
- **Okuma görünümleri:** `0x10` ve `0x05` (`0x680`+) yazmadan hemen sonra da aynı değeri gösterdi. İkisi
  de aynı hafızayı okuyor; hangisinin RAM, hangisinin flash olduğu bu yolla ayırt edilemiyor.

## Firmware analizi

Kaynak: `Upgrade Package.exe` içindeki fabrika imajı (derleme 2021-12-28; depoda yok). Capstone ile Thumb
olarak açıldı. Adresler flash adresi.

### USB komut işleyicisi (`0x2050`)

- Gelen 64 bayt `0x200000D6` tamponuna kopyalanıyor.
- Uzunluk = bayt 4, adres = bayt 5-6.
- Komut (bayt 3), Keil `switch` yardımcısıyla (`0x8AE0`) 18 kollu bir tabloya (`0x20B0`) gidiyor.

**Firmware'in tanıdığı komutların tam listesi** ✅:

| Komut | İşlem | Flash tabanı | Not |
|---|---|---|---|
| `01` / `02` | başlat / bitir | | bayrak; veriye dokunmuyor ❓ |
| `03` / `04` | oku / **yaz** | `0xA000` | yetenek başlığı. `04` **asla** gönderilmez |
| `05` / `06` | oku / yaz | `0xA080` | ayar alanı (profiller + tuş tabloları + renkler) |
| `07` / `08` | oku / yaz | `0xA100` | tuş tablosu (= `05` adresi + 0x80) |
| `09` / `0A` | oku / yaz | `0xAF00` | makro deposu ❓ (fabrika imajında boş) |
| `0F` | sadece oku | `0xD000` | fabrika tuş tablosu kopyası |
| `10` / `11` | oku / yaz | `0xA700` | M1-M4 renk setleri (= `05` adresi + 0x680) |
| `0B`-`0E`, `≥ 0x12` | yok | | cevapta bayt 7 = `0xFF` (hata) |

- **Okuma:** flash'tan doğrudan kopyalanıyor (`0x2234`).
- **Yazma:** hemen `0x803C`'deki flash rutinine gidiyor. Bu rutin flash denetleyicisine (`0x40062000`)
  64 baytlık sayfalarla yazıyor. Arada RAM tamponu ya da gecikme yok.
- **Sonuç: canlı mod yok.**
  - **`0x12` / `0x13` (OpenRGB V2'nin canlı renk komutları) bu firmware'de yok.**
  - USB'den gelen her renk / efekt yazması bir flash yazmasıdır.
  - Gerçek zamanlı efektler (müzik, saniyede birçok güncelleme) stok firmware ile **yapılamaz**.
  - Seyrek olaylar (oyunda ölüm, seviye) her biri bir flash yazması olarak mümkün. Yazma sayısı
    flash dayanıklılığına göre sınırlanmalı.
- **Flash dayanıklılığı** (veri sayfası): 64 baytlık sayfa başına en az 10.000, tipik 100.000 sil + yaz.
- **Yazma rutini `0x803C` ayrıntısı** ✅: veriyi kelime kelime FMC'ye veriyor, sayfa sınırını
  geçince ve sonda `START` ile sayfayı yazıyor. Yani **bir paketin değdiği her sayfa bir döngü**. Aynı sayfaya
  iki paket = iki döngü. Arayüzün yazma planı buna göre en aza indiriliyor (`led::yazma_plani`). M setleri
  flash'ta sayfaya hizalı (`0xA700 + 0x200 × (M−1)`): `0x11` adresinin sayfası = adres / 64.
- **`0x02` (bitir)** sadece bir bayrağı (`0x20000004` bit 8) temizliyor; flash'a yazdığına dair kod
  bulunmadı ✅.
- **Klavyenin kendi kayıtları:** profil bloğu (`0x0BC4`, M tuşu sonrası), MR / REC kayıtları (`0x0918`,
  `0x099A`, `0x09BA`), fabrika ayarına dönüş (`0x0608`-`0x073E`, `0x4FEE`-`0x500A`, `0x8286`-`0x83A2`).
  Bütün flash yazmaları `0x803C`'den geçiyor.
- **Bootloader'a atlama** ✅: 8 baytlık feature report `AA 55 A5 5A FF 00 33 CC` gelince (sadece arayüz 0'dan)
  firmware ROM bootloader'a atlıyor (`0x1D0C`). Arayüz uygulaması bu diziyi **asla** göndermez; sadece QMK
  kurulumu için komut satırı aracı ve kurulum sihirbazı kullanır. Ayrıntı:
  [YOL2_ARASTIRMA.md](YOL2_ARASTIRMA.md), kurallar: [GUVENLIK.md](GUVENLIK.md).
- **Yazma sınırı:** firmware sadece `0xA000` ≤ adres < `0xD400` aralığına yazıyor (`0x8046`).
  - ⚠️ Bu aralık **fabrika kopyalarını** (`0xCF00`-`0xD3FF`) da içeriyor.
  - `0x0A` ile büyük bir adrese yazmak FN + PRTSC kurtarmasını bozabilir. Bu yazılım bu bölgeye
    **asla** yazmaz.

### Flash düzeni

| Flash | İçerik |
|---|---|
| `0x0000`-`0x9FFF` | Program (vektör tablosu 0'da; reset `0x8895`) |
| `0xA000`-`0xA07F` | Başlık (`0x03` cevabı) |
| `0xA080`-`0xB07F` | Ayar alanı (`0x05` adres 0x000-0xFFF; ayrıntı yukarıda) |
| `0xAF00`-`0xCEFF` | Fabrika imajında boş. Fabrika ayarına dönüşte `0xAF00` (128 bayt) ve `0xCB00`-`0xCEFF` sıfırlanıyor. Makrolar ❓ |
| `0xCF00`-`0xCFFF` | Fabrika başlığı + profil blokları |
| `0xD000`-`0xD1A3` | Fabrika tuş tablosu |
| `0xD200`-`0xD9FF` | Fabrika M1-M4 renk setleri ✅: M*N* = `0xD200 + 0x200 × (N−1)` (`0x0706`, `0x06BC`) |

- **Fabrika ayarına dönüş (FN + PRTSC):** `0x8270` civarındaki rutin. Fabrika kopyalarını asıl alana
  geri yazıyor.

### Klavye içi işlevler

- **`05 xx` tuş işlevlerinin dağıtıcısı:** `0x3C00`. Değerler: 01, 04, 0E, 0F, 11-19, 1A, 1D, 1E, 1F,
  25. Çözülenler:
  - **`0F` M tuşu:** profil `+0x17` = M no, efekt = `0x14`, sonra "profili kaydet" bayrağı. Yani M
    tuşuna basmak da flash'a yazıyor.
  - **`18` tekerlek modu:** profil `+0x12` 0 ↔ 1.
  - FN (`02`), Rec (`19`), MR (`25`) çözüldü, aşağıda "FN katmanı ve `05 xx` işlevleri".
- **Efekt çizimi:** aktif efekt RAM'de `0x200000AC`'de (profil bloğunun RAM kopyası).
  - `0x7C82`'de efekte göre dallanıyor: 07 / 08 / 09 tepkili efektler, 10-12, 14 (tuş başına renk).
  - ~~FN + HOME döngüsü `0x4012`'de~~ Düzeltme: `0x4012`'deki `0x10 → 0x11 → 0x12` döngüsü **FN + PGDN**
    (`05 16`). Tam liste aşağıda.
- **Tuşa tepki veren hazır efektler** (07 İz bırakmadan, 08 Dalgalı, 09 İz bırakmadan hızlıca koş;
  muhtemelen 0E Birikme de) tamamen klavyenin içinde çalışıyor. USB trafiği ve flash yazması yok.

### FN katmanı ve `05 xx` işlevleri ✅ (Ghidra)

Kaynak: Ghidra 12.2 ile decompile.

- **Tuş olayı akışı (`0x453E`):** konum no = sütun × 7 + satır.
  - FN basılıysa ve konum FN tablosundaysa, kayıt **FN tablosundan** gelir. Değilse kullanıcı tuş
    tablosundan gelir (`0xA100 + 0x200 × profil`, `0x07` / `0x05 +0x80` alanı).
  - Kaydın ilk baytına göre: `02` tuş, `03` medya, `04` ❓, `05` özel işlev (`0x3890`), `0D` G tuşu.
- **FN tablosu program flash'ında:** konumlar `0x8DD0` (32 bayt), işlevler `0x8DF0` (32 × 3).
  - USB ile değiştirilemez. Yani FN kombinasyonları tuş atamasıyla bozulmaz.
  - Tek şart, FN tuşunun kendisinin (`05 02 02`, satır 5, sütun 5) tabloda kalması.

| FN + | Kayıt | İşlev |
|---|---|---|
| F1 … F12 | `03 xxxx` | Medya: `0183` oynatıcı, `00EA` ses −, `00E9` ses +, `00E2` sessiz, `00B7` durdur, `00B6` önceki, `00CD` oynat, `00B5` sonraki, `018A` e-posta, `0223` ana sayfa, `0192` hesap makinesi, `0221` ara |
| Sol Win | `05 04` | Win kilidi (sadece RAM'de, kaydedilmiyor) |
| PRTSC | `05 08` | Fabrika ayarına dönüş |
| ↑ / ↓ | `05 09` / `05 0A` | Parlaklık +1 / −1 (0-5) |
| TR `-` / TR `*` (ABD `=` / `-`) | `05 0B` / `05 0C` | Hız değeri −1 (daha hızlı) / +1 (0-5) |
| → | `05 0D` | Renk döngüsü (profil +8, yukarıda) |
| ← | `05 0E` | Yön `00` ↔ `FF` |
| INS | `05 11` | Efekt `04 → 05 → 06` |
| DEL | `05 12` | Efekt `01 → 02 → 03` |
| HOME | `05 13` | Efekt `08 → 07 → 09` (kılavuzdaki "Coastal" = `09`) |
| END | `05 14` | Efekt `0B → 0A → 0C` |
| PGUP | `05 15` | Efekt `0D → 0E → 0F` |
| PGDN | `05 16` | Efekt `10 → 11 → 12` |
| PAUSE | `05 1D` | Yan LED modu |
| SCRLK | `05 1E` | Yan LED hızı |
| REC (basılı tut) | `05 1B` | Bütün G makrolarını sil |
| MR (basılı tut) | `05 1F` | Bütün M slotlarını sil |

- Grup tuşunda efekt o grupta değilse ilk efekte geçilir. Tekrar basınca grup içinde döner.
- `05 17`: tabloda var ama hiçbir tuşa bağlı değil.
- **FN ile yapılan değişiklikler FN bırakılınca kaydedilir** ✅: işlevler sadece RAM'i değiştirip bir bayrak
  kuruyor (`bayrak0` bit 28). FN bırakılınca "profili kaydet" bayrağı kuruluyor ve profil bloğu bir kez
  flash'a yazılıyor (`0x0BC4`). Yani FN basılıyken 10 kez ↑ = bir flash yazması.

### Makro biçimleri ✅ (firmware; USB'den yazma denenmedi)

**1. Yazılım makroları** (`0x09` oku / `0x0A` yaz, flash `0xAF00`; tuş kaydı `05 01 NN`):
- `0xAF10 + 2 × NN`: makro *NN*'nin `0xAF00`'a göre konumu (16 bit, küçük uçlu).
- Makronun başı (4 bayt): olay sayısı (16 bit, küçük uçlu), tekrar sayısı, ❓.
- Arkasından 4 baytlık olaylar:
  - bayt 0 + bayt 1'in alt 4 biti = **bu olaydan sonraki** bekleme (12 bit). Birim hesapla ~9,9 ms ❓:
    SysTick 0,3 ms (`0x8818`: saat × 3 / 10000), sayaç 33 adımda bir azalıyor (`0x0280`). En çok ~40 sn;
  - bayt 1 bit 7 = bas (1) / bırak (0); bayt 1 bit 4-6 = tür (2 = klavye; başka türler yok sayılıyor ❓);
  - bayt 2 = 1 ise bayt 3 değiştirici maskesi, değilse bayt 3 HID tuş kodu.
- Fabrika ayarına dönüş sadece `0xAF00`'dan 128 baytı (başlık + konum tablosu) sıfırlıyor.
- Alan `0xAF00`-`0xCAFF` (7 KB). ⚠️ `0x0A` adresi bu aralıkta tutulmalı. Daha büyük adres önce Rec
  makrolarına, sonra fabrika kopyalarına (`0xCF00`-) yazar.

**2. Klavyede Rec ile kaydedilen makrolar** (flash `0xCB00 + 0x140 × profil + 0x40 × N`, N = 0-4 = G1-G5):
- Her biri 64 bayt. Baytlar: HID kodu (bas + bırak), `FF m` (değiştirici bas), `FE m` (değiştirici bırak).
  `< 4` olan bir bayt sonu belirtiyor.
- Kayıt bitince firmware G tuşunun kullanıcı tablosundaki kaydını `05 1A 0N` yapıyor (3 bayt flash
  yazması, `0x0918`). G tuşunun ışığı buna bakarak yanıyor.

## OpenRGB "EVision" kaynağı

- **Kaynak:** `Controllers/EVisionKeyboardController/` (GPL-2.0-or-later). Bütün `Controllers` klasörü
  indirilip tarandı. Kod kopyalanmaz, sadece protokol bilgisi alınır.
- **Bizim kimlik:** `0C45:5004` sadece EVision V1 dedektöründe geçiyor (arayüz 1, UsagePage `0xFF1C`).
  Klavyeye özel hiçbir şey yok, tamamen genel bir sürücü.
- **Aynı PID başka klavyelerde de var:** Redragon K550, K552, K556, K582, K585, K530 klonları ve bizim
  K3. Hepsinde firmware farklı.
- **Bizim firmware'in sürümü 1.00** (USB `bcdDevice 0x0100`; firmware yükleyicisindeki derleme tarihi
  2021-12-28).
- **Hata kaydı #5581** (K556, aynı PID ve işlemci, firmware 1.07):
  - Bazı efekt numaraları farklı: 01 = Breathing, 03 tekrar, 04 / 07 / 11 bozuk, 0B = Spectrum.
  - Hız aralığı 0-10.
  - Klavye `0x11` renk verisi alınca kendiliğinden özel moda geçiyor.
  - **Sonuç:** efekt numaraları, hız ve parlaklık aralıkları için OpenRGB değil, bizim programın
    listesi (`0x03` cevabı + `Main.ini`) ve kendi testlerimiz esas alınır.
- **Renk düzeni uymuyor:** OpenRGB V1'in matrisi (6×23, 126 LED, satır genişliği 21) bizimkine uymuyor.
  Bizde satır genişliği 20 ve 144 LED yeri var. OpenRGB bizim klavyede tuş renklerini kaydırırdı.
- **Başlat/bitir farkı:** OpenRGB V1 yazarken `0x01` / `0x02` hiç göndermiyor ve modları "otomatik
  kaydet" diye işaretliyor. Orijinal program ise her şeyi `0x01 … 0x02` ile sarıyor. **Biz orijinal
  programı taklit ederiz.**
- **V2'nin okuma ve cevap biçimi:**
  - Okumalar `0x01` / `0x02` olmadan yapılıyor; sadece yazmalar sarılıyor.
  - Cevapta bayt 7 = **hata kodu** (0 = başarılı), bayt 4 = dönen uzunluk.
  - Aynı tanıtıcıdan rapor kimliği farklı paketler de gelebiliyor (ör. bizim `03 01 04` olayı). Bunlar
    cevap beklerken atlanıyor.
  - Pakete en fazla 56 bayt veri sığıyor.
- **Hata kaydı #4045** (K585, aynı PID, M1-M4'lü): OpenRGB de sadece M1'e yazabiliyor. M2-M4'ü yazan
  herkese açık bir çözüm yok.
- **Hata kaydı #2780** (K555): çok hızlı art arda güncellemede iletişim takılıyor. Her paketten sonra
  yankı beklenir, gönderim hızı sınırlanır.
- **Hata kaydı #6059** (başka bir EVision): parlaklık aralığı cihaza göre değişiyor (0-3 olan var).
  Bizde aralık 0-5 (firmware analizi).
- **USB tanımlayıcıları** (bizim kayıttan) ✅:
  - Arayüz 0: boot klavye, EP `0x81`, 8 bayt, 1 ms.
  - Arayüz 1: HID, rapor tanımlayıcısı 113 bayt, EP `0x82`, 64 bayt, 1 ms.
  - Yoklama hızı şu an 1000 Hz.
- **Windows'taki HID koleksiyonları** (`pusat liste`) ✅:
  - `MI_00`: klavye (UsagePage `0x01`, Usage `0x06`).
  - `MI_01&Col01`: ikinci klavye koleksiyonu (`0x01` / `0x06`; muhtemelen NKRO).
  - `MI_01&Col02`: sistem kontrolü (`0x01` / `0x80`).
  - `MI_01&Col03`: tüketici / medya tuşları (`0x0C` / `0x01`).
  - `MI_01&Col04`: **ayar kanalı** (`0xFF1C` / `0x92`). Program sadece bunu açar.

## Güvenlik kuralları

Tamamı: [GUVENLIK.md](GUVENLIK.md).

- Salt okuma komutları (`0x03`, `0x05`, `0x10`) güvenli ✅. Okumalar `0x01` / `0x02` ile sarılmaz.
- Yeni bir komut ya da yeni bir yazma adres aralığı programa ancak klavyede denenip doğrulandıktan sonra
  eklenir. Program şu an sadece `0x11` ile M1-M4 renk setlerine yazıyor.
- `0x06` ve `0x11` sadece kayıtta görülen adres aralıklarına yazılır.
- `0x11` flash'a yazar; canlı efektlerde kullanılmaz.
