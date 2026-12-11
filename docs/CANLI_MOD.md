# Canlı Mod (Yol 2, QMK)

Firmware tarafı: `qmk/keyboards/pusat/k3pro/k3pro.c`, keymap `pusat`. Bilgisayar tarafı:
- Protokol çekirdekte: `crates/pusat-core/src/canli.rs` (testli). Bootloader komutu (`0x57`) bilerek yok.
- CLI: `pusat qmk merhaba | goster | kapat` (`crates/pusat-cli/src/qmk.rs`). LED eşlemesi bununla yapıldı.
- Arayüz: "Klavyede canlı göster" anahtarı (`app/src-tauri/src/canli_is.rs`), canlı kaynaklar
  (`app/src-tauri/src/kaynak.rs`), aşağıda.
- Güncel firmware: sürüm 6, **protokol 2**. Protokol 2 klavyede saklanan 5 tasarımı (M1-M4, MR) ve efekt
  ayarlarını ekledi; aynı raw HID kanalında, aşağıdaki tabloda `0x58`-`0x5D`.

## Amaç

Bilgisayardaki program (oyun durumu, müzik) LED renklerini **saniyede onlarca kez** değiştirir. Yan LED'ler ve
G / M ışıkları dahil 140 kanalın hepsi tek tek kontrol edilir. Logo kontrol edilemiyor (donanım). NUM / CAP /
SCR / WIN göstergeleri matriste değil, ayrı pinlerde ve sadece aç / kapa.

- **Flash'a hiç yazılmaz.** Renkler RAM'deki bir tampona gider. Aşınma sıfır.
- Program kapanır ya da çökerse klavye kendi efektine döner (zaman aşımı).
- İstenen LED'ler canlı, kalanlar klavyenin efektinde kalabilir (maske). Örnek: yan LED'ler müziğe göre,
  tuşlar kendi efektinde.

## Bağlantı

- QMK'nin raw HID arayüzü: `0C45:5104`, UsagePage `0xFF60`, Usage `0x61`, 32 baytlık rapor (rapor
  numarası yok).
- Stok firmware `0C45:5004`. Program, hangi PID'in bağlı olduğuna bakarak Yol 1 / Yol 2 protokolünü seçer.
  İkisi birbirine karışmaz: stok ayar kanalı UsagePage `0xFF1C`.

## Paketler

Bayt 0 = komut, bayt 1 = `0x4B` ('K', imza). Klavye her paketi aynı biçimde geri gönderir, bayt 1 = durum
(`0` tamam, `1` hata). Program cevapları bekleyebilir (akış kontrolü) ya da yok sayabilir.

| Komut | Ad | Veri | Ne yapar |
|---|---|---|---|
| `0x50` | MERHABA | | Cevap: [2] protokol sürümü (2), [3] LED sayısı (140), [4] satır (7), [5] sütun (20), [6] canlı açık mı. Sürüm 2: [7] tasarım sayısı (5), [8] seçili tasarım (0 = efekt), [9] kayıtlı tasarımlar (bit 0 = M1 … bit 4 = MR). Sürüm 1 [7..]'yi değiştirmez (gönderilen sıfırlar döner) |
| `0x51` | CANLI_AC | [2] zaman aşımı × 100 ms (0 = 2 sn) | Canlı modu açar. Kapalıyken açılırsa maske "hepsi" olur |
| `0x52` | CANLI_KAPAT | | Hemen kendi efektine döner |
| `0x53` | MASKE | [2..19] 140 bit | Hangi LED'ler canlı: LED *i* → bayt *i* / 8, bit *i* % 8 |
| `0x54` | RENK | [2] ilk LED, [3] adet (≤ 9), [4..] R G B × adet | Tampona yazar |
| `0x55` | DOLDUR | [2..4] R G B | Bütün tamponu tek renge boyar |
| `0x56` | TUT | | Sadece zaman aşımını yeniler |
| `0x57` | BOOTLOADER | [2..9] `AA 55 A5 5A FF 00 33 CC` (stokla aynı dizi) | Cevap verir, sonra ROM bootloader'a geçer (`0C45:7040`). Dizi tutmazsa hata. Tuşlardan bağımsız kurtarma yolu; QMK kurulum sihirbazı ve CLI (`pusat bootloader hazirla` / `gonder`) QMK takılıyken bunu kullanır |
| `0x58` | TASARIM_KAYDET | [2] tasarım 1-5 | ⚠️ **Flash'a yazar.** Canlı tamponu (RENK / DOLDUR ile yüklenmiş) tasarım yerine yazar; sadece içeriği değişen sayfalar silinip yazılır. Cevap [3] yazılan sayfa (0-7), [4] firmware'in karşılaştırması tuttu mu. Durum 2 = flash hatası. Sayfa başına ~70 ms: 7 sayfa 500 ms'yi aşar, program bu komutta 3 sn bekler |
| `0x59` | TASARIM_OKU | [2] tasarım 1-5, [3] ilk LED, [4] adet (≤ 9) | Cevap [5..] R G B × adet. Kayıtlı olup olmadığı MERHABA [9]'da |
| `0x5A` | TASARIM_SEC | [2] 0 (efekt) ya da 1-5 | Kayıtlı değilse hata. Seçim klavye ayarına, 3 sn sonra |
| `0x5B` | EFEKT_OKU | | Cevap [2] efekt (1 = düz renk), [3] renk (H), [4] doygunluk, [5] parlaklık, [6] hız, [7] ışık açık, [8] efekt sayısı (43), [9] en yüksek parlaklık, [10] yan LED modu, [11] ışık zaman aşımı (dk, firmware sürüm 5+) |
| `0x5C` | EFEKT_AYARLA | [2] efekt, [3] H, [4] S, [5] V, [6] hız, [7] ışık açık, [8] yan LED modu, [9] bit 0 = seçili tasarımı kapat, [10] ışık zaman aşımı (dk, 0 = yok; sürüm 5+) | FN tuşlarıyla aynı: RAM'de değişir, 3 sn boşta kalınca bir kez kaydedilir. Aynı efekt yeniden seçilirse animasyon baştan başlamaz |
| `0x5D` | AKTIF | | Sürüm 5+. Kullanıcı bilgisayarda etkin (ör. fare): ışık zaman aşımı sayacını sıfırlar. Sadece RAM. Program, bilgisayar kullanılırken (Windows `GetLastInputInfo`, fare dahil) 10 sn'de bir gönderir; Ayarlar'dan kapatılabilir |

- **Zaman aşımı:** her geçerli paket sayacı sıfırlar. Süre dolarsa canlı mod kendiliğinden kapanır.
- **Tam kare:** 140 LED / 9 = 16 RENK paketi. USB tam hız, raw HID 1 ms aralıkla: kare başına ~16 ms, yani
  **~60 kare/sn**. Sadece yan LED'ler (14 LED = 2 paket): ~500 kare/sn.
- **LED numarası = satır × 20 + sütun**, Yol 1'deki numarayla aynı. Arayüzün klavye çizimi ve desen
  araçları değişmeden kullanılır.
- Bellek: tampon 420 + maske 18 bayt RAM (çipte 8 KB var; derlemede 268 bayt boş kalıyor).

## Tasarımlar (protokol 2)

- **Yer:** `k3pro.c` → `tasarim_alani`, `.rodata.k3_tasarim` bölümü, 64 bayta hizalı. Linker yerleştirdiği
  için kodla çakışamaz (ör. `0xA240`-`0xAB00`; EEPROM'un 1 KB'ı `0xFBC0`'tan başlıyor).
- **Biçim:** her tasarım 7 sayfa (448 bayt): 140 LED × RGB (420), `K3T` + biçim sürümü 1, Fletcher-16 sağlaması
  (2 bayt), gerisi 0. İmza ya da sağlama tutmazsa tasarım yok sayılır (yarıda kalmış yazma dahil).
- **Kaydetme:** bilgisayar tasarımı canlı tampona yükler (ek RAM gerekmez), TASARIM_KAYDET onu yazar.
  Firmware sadece içeriği değişen sayfaları siler ve yazar; sonra bütün yeri karşılaştırır. Program ayrıca
  geri okuyup karşılaştırır. Yazma sadece tasarım bölgesinin içinde, sayfaya hizalı adreslere izin verilir.
- **Tuşlar:** M1-M4 ve MR (`TASARIM_1`-`5`) tasarımı seçer; seçili olana tekrar basınca efekt. Kayıtlı
  olmayan M'ye basmak bir şey yapmaz. Seçim klavye ayarına (EEPROM, `k3_ayar_t.tasarim`) 3 sn sonra yazılır.
  M1-M4 ve MR ışıkları da tasarımın parçası: gösterge istenirse tasarımda o M'nin ışığı boyanır.
- **Firmware güncellemesi** bütün imajı yazdığı için tasarımları siler (EEPROM ayarlarıyla birlikte).
  Bilgisayardaki kopyadan (`tasarimlar.json`) "Klavyeye kaydet" ile geri yüklenir.

## Efektler (protokol 2)

Efekt numarası = QMK'nin efekt sırasında `keyboard.json`'da açık olanların yeri (0 = yok). 43 efekt:

1 düz renk, 2 harfler / kontrol tuşları, 3 geçiş yukarıdan aşağı, 4 sabit gökkuşağı (GRADIENT_LEFT_RIGHT),
5 nefes, 6-7 kayan bant, 8 dönen spiral, 9 renk döngüsü, 10 gökkuşağı dalgası → (varsayılan), 11 ↓, 12 ok,
13 halkalar, 14 çift merkez, 15 fırıldak, 16 spiral, 17 fener (iki renk), 18 fener (gökkuşağı), 19 çift
fırıldak, 20 açan çiçek, 21 yağmur, 22 şeker yağmuru, 23 renk nefesi, 24 sarkaç, 25 renk dalgası, 26 piksel
yağmuru, 27 ısı haritası, 28 dijital yağmur, 29-36 tuşa basınca (basınca yan, renk değiştir, halka(lar),
artı(lar), ışın(lar)), 37-40 sıçrama(lar) (gökkuşağı / tek renk), 41 yıldızlar, 42 yıldızlar (iki ton), 43 nehir.

Arayüzdeki ad ve açıklamalar `app/ui/efekt.js` → `LISTE`. `keyboard.json`'daki efekt listesi değişirse o
liste de değişmeli; klavye efekt sayısını bildirir, tutmazsa arayüz numaraları gösterir.

**Flash aşınması:** efekt ayarları QMK'nin aşınma dengeli EEPROM'una gider (1 KB, 16 sayfa). Değişmeyen
bayt yazılmaz; değişenler bir günlüğe eklenir, sayfalar sadece günlük dolunca (kabaca 50-60 kayıtta bir)
silinir. Kayıt 3 sn boşta kalınca yapıldığı için bir kaydırma / tekerlek çevirme tek kayıttır. Sayfa başına
en az 10 000 silme ile en az ~500 000 kayıt.

## Işık katmanları (alttan üste)

1. QMK efekti (FN ile seçilen; ayarları 3 sn boşta kalınca bir kez flash'a yazılır).
2. Yan LED modu (FN + Pause): efekti izle / kapalı / sabit renk.
3. **Tasarım** (M1-M4, MR ile seçilen; bütün LED'ler, M ışıkları dahil).
4. **Canlı mod** (maskedeki LED'ler).
5. **FN ipucu:** FN basılıyken FN katmanında işi olan tuşlar yanar, gerisi söner. Kırmızı = dikkat
   (FN + Esc bootloader, FN + PrtSc varsayılan ayarlar), turuncu = ışık ayarları, mavi = medya ve uygulamalar,
   yeşil = Win kilidi, beyaz = FN.
6. **Işık zaman aşımı:** ayarlanan dakika boyunca tuşa / tekerleğe dokunulmazsa ve bilgisayar AKTIF
   göndermezse her şey söner; ilk tuşta döner. Varsayılan 30 dk (Windows'un ekran kapanma süresi).
   Klavye sadece kendi kullanımını görür: uzun süre sadece fareyle çalışırken de söner (program açıksa
   AKTIF bunu önler).
7. LED testi (FN + Rec), en üstte.

Tasarım ve canlı mod genel parlaklıkla (FN + ↑ ↓, tekerlek) ölçeklenir: renk × parlaklık / en yüksek.

En sonda, sürücüye girerken: G1-G5, Rec, M1-M4, MR ve numpad üstü 4 tuş tek renkli beyaz LED. Rengin en
parlak kanalı parlaklık olur (sürücü yaması 03 + `sn32f2xx_renk_kb`). Programdan siyah verilirse söner, başka
her renk beyaz yanar. Caps / Win göstergeleri gerçek gösterge LED'lerinde, tuş ışığına bindirilmiyor.

## Program tarafı

### Çekirdek (`pusat_core::canli`)

- Her paket cevabı beklenir (akış kontrolü, 500 ms). Cevap durumu 0 değilse hata.
- `kare(eski, yeni)`: sadece değişen LED'ler gider. Değişenler soldan 9'luk pencerelerle örtülür (en az
  paket). Bütün LED'ler aynı renkse tek DOLDUR.
- `baslat`: CANLI_AC + MASKE (hepsi) + tam kare (DOLDUR siyah + sadece yanan LED'ler).
- Kareler 420 bayt; arayüzün 432 baytlık (stok, 144 LED) tamponu da kabul edilir, 140'tan sonrası yok sayılır.

### Arayüz

- Uygulama PID'e bakar: `5104` görünce QMK düzenine geçer (`body.qmk`). Klavye takılı değilse son bilinen
  firmware'in düzeni kalır; QMK tasarımları klavyesiz de düzenlenir.
- **M1-M4 ve MR = bilgisayarda saklanan 5 tasarım**: `%APPDATA%\local.pusat-k3.ayar\tasarimlar.json`
  (her biri 432 bayt, onaltılık). Değişiklikler 400 ms sonra kendiliğinden kaydedilir (geçici dosya + taşıma).
  Dosya bozuksa dokunulmaz, hiçbir şey kaydedilmez. Dosya yoksa tasarımlar boş başlar.
- "Klavyeden oku", "Klavyeye yaz", "Değişiklikleri geri al" (stok düğmeleri) QMK'da gizli; geri adım
  (Ctrl+Z) var.
- Çizime eklenenler: üst şerit (G1-G5, Rec, M1-M4, MR; beyaz LED, ekranda en parlak kanal kadar beyaz
  görünür) ve iki yan şerit (7'şer nokta). Desenler ve "Hepsini boya" bunları da kapsar; iki grup düğmesi
  ("Yan şeritler", "Üst şerit").
- **"Klavyede canlı göster"** anahtarı: seçili tasarımı anında klavyede gösterir. Arka planda bir iş
  parçacığı (`canli_is.rs`) en yeni kareyi alır, arada birikenleri atlar, sadece değişen LED'leri yollar.
  Boşta saniyede bir MERHABA gönderir: hem zaman aşımını yeniler hem canlı modun açık olduğunu denetler
  (kapanmışsa yeniden açar). Zaman aşımı 3 sn. Program kapanınca CANLI_KAPAT; çökerse 3 sn içinde klavye
  kendi efektine döner.
- Anahtarın durumu hatırlanır: açıksa QMK takılınca (açılışta ya da yeniden takılınca) kendiliğinden başlar.
  Klavye çıkarılınca canlı mod durur, mesaj çıkar.
- Sekmede ✓ = klavyede kayıtlı ve aynı, ● = klavyedekinden farklı, işaretsiz = klavyede yok. "Klavyeye
  kaydet" seçili tasarımı yazar; sonuçta kaç sayfa yazıldığı görünür.
- Tek seferlik işler (okuma, kaydetme, efekt) canlı mod açıksa onun bağlantısında sırayla çalışır
  (`canli_is::calistir`), değilse kısa bir bağlantı açılır.
- "Efektler" bölümü: 43 efekt beş grupta, kaydırıcılar, ışık aç / kapa, yan şerit modu, ışık zaman aşımı.
  Açıkken canlı mod duraklar (yoksa efekti örter), 2 sn'de bir klavyedeki değişiklikleri (FN, M tuşları) okur.

### Canlı kaynaklar (`app/src-tauri/src/kaynak.rs`)

Program açıkken (tepside de) arka planda: klavyede seçili tasarıma göre canlı kaynak çalışır, kareler
seçili tasarımın (bilgisayardaki kopyası) üstüne çizilir. Klavye MERHABA ile 0,3-1 sn'de bir okunur.
- **Ayarlar** (`ayarlar.rs`, `%APPDATA%\local.pusat-k3.ayar\ayarlar.json`, arayüzde Ayarlar bölümü, hemen
  geçerli): her M'nin kaynağı (yok / LoL / müzik; varsayılan M1 LoL, MR müzik), LoL maçında otomatik geçiş
  (LoL'a bağlı ilk M'ye), müzik stili (0 gökkuşağı, bas solda; 1 ortadan yayılan, bas ortada, renk yüksekliğe
  göre yeşil → kırmızı), AKTIF gönderme. "Windows'la başlat" da burada.
- **Hakem** (`hakem.rs`): editör önizlemesi ve kaynak aynı anda isterse kaynak kazanır; kaynak susunca
  önizleme sürer, o da yoksa canlı mod kapanır (klavye kendi tasarımını gösterir).
- **LoL** (`lol.rs`): Riot Live Client Data API (`https://127.0.0.1:2999/liveclientdata/allgamedata`,
  maçta 4/sn). F1-F12 can (ölünce yeniden doğma sayacı, gerisi kararır), numpad mana / enerji, can < %25
  boş tuşlar kırmızı nabız, harcanmamış puanda Q W E R. Olaylar bütün klavyede hızlıca yanıp yavaşça söner
  (kill altın, takım hedefleri hedefin renginde). Oyun sonu: zafer komple mavi, yenilgi komple kırmızı.
  Olay adları: ChampionKill, DragonKill (DragonType), HordeKill (boşluk böcekleri, her biri ayrı),
  HeraldKill; KillerName = Riot oyun adı. Maç başlayınca LoL'a bağlı tasarım seçilir (TASARIM_SEC), sonuçtan
  8 sn sonra (ya da API kapanınca) önceki seçime dönülür (maçta başka bir M seçildiyse dokunulmaz). Önceki
  seçim `lol_onceki.txt`'de de durur (3 saat geçerli): program maç ortasında yeniden başlarsa da doğru yere
  döner. Bekleme süreleri API'de yok, tahmin edilmiyor. TFT'de çalışmaz.
- **Müzik** (`muzik.rs`): varsayılan çıkış aygıtı WASAPI loopback (cpal), sadece müziğe bağlı tasarım
  seçiliyken. 2048 örnek FFT, 23 logaritmik bant (40 Hz - 16 kHz) x'e göre; yan şeritler ses seviyesi,
  G1-G5 / Rec bas. Sessizlikte (WASAPI paket göndermez) kare yok.
- **Ek kaynak** (isteğe bağlı): `app/src-tauri/src/ek_kaynak.rs` yazılıp `--features ek-kaynak` ile
  derlenirse Ayarlar'daki listeye bir kaynak daha eklenir (varsayılan M4). Dosya depoda yok; vermesi
  gerekenler `app/src-tauri/Cargo.toml`'daki notta. Örnek olarak `lol.rs` ve `muzik.rs`.
- Canlı kaynak, seçili tasarımın bilgisayardaki kopyasının üstüne çizer. Kaynağa bağlı M'nin klavyede de
  seçilebilmesi için o tasarımın bir kez "Klavyeye kaydet" ile yazılmış olması gerekir (boş M'ye basmak bir
  şey yapmaz).
- Firmware güncellemesi öncesi tepsiden çıkılmalı: program saniyede bir klavyeyle konuşuyor. QMK kurulum
  sihirbazı program açıkken çalışmayı reddeder.
- **LED renk notu:** bu LED'lerde yeşile az mavi bile karışsa camgöbeği, loş sıcak renkler (ör. `55,32,22`)
  pembe görünüyor. Mavisiz, doygun değerler daha doğru çıkıyor: yeşil `0,255,0`, turuncu `255,80,10`,
  krem `255,210,150`, kırmızı `255,0,0`.

## Açık konular

- Yan şeritler ışık yolu: 7 LED içeride karışıyor. Desen araçlarında yan LED'ler keskin noktalar değil,
  geçiş olarak görünür.
- Başka kaynaklar düşünülebilir: CS2 / Dota 2 Game State Integration, ekran rengi, animasyonlar
  ([GUVENLIK.md](GUVENLIK.md) → anti-cheat kuralları). Yan LED'ler için ayrı kaynak seçimi (maske hazır).
- VIA (tuş atamayı yeniden yüklemeden değiştirme) yok: EEPROM önbelleği RAM'e sığmıyor. Tuş atama ve
  makrolar için ileride küçük bir protokol düşünülebilir.
