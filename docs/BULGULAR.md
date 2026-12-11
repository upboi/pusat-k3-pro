# Monster Pusat K3 Pro: Bulgular ve Kararlar

Klavyenin fiziksel yapısı, FN kombinasyonları, M1-M4 / G1-G5'in klavyedeki çalışması ve kurtarma yolu
(FN + PRTSC): [KLAVYE.md](KLAVYE.md).

İki yol var:

- **Yol 1 (stok):** klavyenin kendi firmware'ine dokunulmaz; onunla konuşan yeni bir ayar programı.
- **Yol 2 (QMK):** firmware SonixQMK tabanlı açık kaynak bir firmware ile değiştirilir. Canlı mod (RAM'e
  yazan, aşınmasız ışık), klavyede kayıtlı tasarımlar ve efektler bununla geliyor. Bkz.
  [YOL2_ARASTIRMA.md](YOL2_ARASTIRMA.md), [CANLI_MOD.md](CANLI_MOD.md).

## Tasarım kararları

- Teknoloji: **Rust** çekirdek (hidapi) + **Tauri** arayüz. Hedef platform Windows.
- Kurulum paketi, otomatik güncelleme, kod imzalama, telemetri yok.
- Klavye WSL'e bağlanmaz (usbipd klavyeyi Windows'tan koparır). HID işleri Windows'ta; WSL sadece QMK
  derlemesi için.
- Arayüz uygulaması ISP / bootloader / firmware güncelleme komutlarını hiç göndermez. Bootloader işleri
  ayrı programlarda (komut satırı aracı ve QMK kurulum sihirbazı). Kurallar: [GUVENLIK.md](GUVENLIK.md).
- Üreticinin firmware'i, kodu ve görselleri dağıtılmaz; sadece protokolü öğrenmek için incelendi.
- Stok firmware'de canlı mod yok; her yazma flash'a gidiyor. Bu yüzden Yol 1'de klavyeye otomatik yazma
  yok: flash'a sadece "Klavyeye yaz" denince yazılır. Oyun tepkisi ve müzik Yol 2'de (RAM'de).
- Protokol USBPcap kayıtlarından çözüldü: [KAYIT_REHBERI.md](KAYIT_REHBERI.md).

## Donanım

| | |
|---|---|
| USB VID:PID | `0C45:5004` (SONiX). Aynı ID başka klon klavyelerde de var (Redragon K582, K530 klonu) |
| MCU | SONiX **SN32F248B** (`SN32F24xB`), ARM Cortex-M0, 64 KB flash, ROM bootloader (BOOT pini) |
| USB string'leri | Üretici `SONiX`, ürün `PUSAT K3 PRO MECHANICAL GAMING KEYBOARD` |
| Firmware sürümü | 1.00 (USB `bcdDevice 0x0100`). Firmware yükleyicisindeki derleme tarihi 2021-12-28 |
| Yerleşim | Tam boy, numpad'li, ISO Türkçe Q (`Main.ini`'de 107 tuş) |
| Ek parçalar | G1-G5, Rec, M1-M4, MR, numpad üstünde 4 tuş, ses tekerleği, NUM/CAP/SCR/WIN göstergeleri, logo LED'i, sol/sağ yan LED şeritleri |

## HID arayüzleri (orijinal programdan)

Orijinal program cihazı `SetupDi*` ile bulup `HidD_GetAttributes`, `HidP_GetCaps` ile eşleştiriyor,
sonra `WriteFile` / `ReadFile` ile konuşuyor (feature report değil, output/input report).

| Arayüz | UsagePage | Usage | Rol | Kod adresi (orijinal exe) |
|---|---|---|---|---|
| Ayar kanalı | `0xFF1C` | `0x92` | Komut gönderme / okuma | `0x4354E4` civarı |
| Tüketici kontrol | `0x000C` | `0x0001` | Klavyeden gelen olayları dinleme (sonsuz okuma döngüsü) | `0x436630` civarı |

Diğer tahmini fonksiyonlar: `0x401F50` cihaz aç, `0x401FF0` rapor oku (timeout parametreli).

Ayar kanalı (kayıt `07_renk`): arayüz 1'e `SET_REPORT` Output, Report ID 4, 64 bayt. Klavye her paketi
endpoint `0x82`'den aynen geri gönderiyor. Bayt 1-2 sağlama toplamı. Ayrıntılar [PROTOKOL.md](PROTOKOL.md)'de.

## Orijinal programın dosyaları (depoda yok)

- `PUSAT_K3_Mechanical_Keyboard/`: kurulu orijinal program (32-bit MFC, 2020, şifresiz).
  - `Skins/Main.ini`: tuş yerleşimi (`KEY_<scancode>=x,y,w,h,'ad'`), 20 ışık efektinin adı, kontrol konumları.
    UTF-16LE, içinde Çince yorumlar var.
  - `Skins/Composite.ini`: makro / tuş atama / medya penceresi.
  - `Skins/UserDengColor_0..3.userd`: kullanıcı renk profilleri (modlar: MMO, MOBA, RTS, CUSTOMIZE1-6).
  - `Skins/language.ini`: `[ENGLISH]` bölümü aslında **Tayca** metin içeriyor → program, daha önce başka
    markalar için de kullanılmış jenerik bir Çin OEM şablonu.
  - `Lang1055.ini` (Türkçe), `Lang0409.ini` (İngilizce).
  - `HidServ.dll`: 2013 tarihli HID yardımcı DLL'i (ana exe bunu import etmiyor, doğrudan HID.DLL kullanıyor).
- Monster'ın sürücü paketi (`pusatk3driver.zip`) iki dosya içeriyor:
  - `PUSAT K3 Mechanical Keyboard.exe`: ayar programının kurulumu (16 MB). Firmware içermiyor.
  - `Upgrade Package.exe`: özelleştirilmiş "SONiX USB MCU ISP Tool", fabrika firmware'ini klavyeye yazan
    yükleyici. **Çalıştırılmaz**; firmware içinden okunur.

## Gömülü firmware

`Upgrade Package.exe` içinde RCDATA kaynakları olarak, şifresiz:

| Kaynak | İçerik |
|---|---|
| 4000 | 64 KB flash imajı. SP=`0x20000B50`, Reset=`0x00008895` |
| 4007 | ISP şifresi (burada yazılmıyor, bu projede kullanılmıyor) |
| 4008 / 4009 | `0C45` / `5004` |
| 4010 | `SN32F24xB` |
| 4013 | `Build time:2021/12/28 14:33` |
| 4014 | Checksum `74CC` |

Çıkarmak için: `py -I tools/extract_firmware.py "Upgrade Package.exe" <çıktı_klasörü>` (çıktıyı depoya
eklemeyin). QMK kurulum sihirbazı aynı işi kendisi yapar (`crates/pusat-cli/src/monster.rs`).

## Orijinal yazılımın özellikleri

- 3 profil, varsayılana dönme
- Işık: aç/kapa, 20 efekt, parlaklık, hız, yön, temel renk / çok renkli, tuş başına özel renk
  (tuş başına renk = programdaki "Sahil" modu, şablonlar FPS/MMO/MOBA/RTS/CUSTOMIZE1-6;
  klavyede **M1**'e yazılıyor, bkz. [KLAVYE.md](KLAVYE.md))
- Efektler (Main.ini sırasıyla): Go with the stream, Clouds fly, Winding paths, The trial of light,
  Breathing, Normally on, Pass without trace, Ripple graff, Fast run without trace, Snow winter jasmine,
  Flowers blooming, Swift action, Hurricane, Accumulate, Digital Times, Both ways, Surmount,
  Fast and the Furious, Coastal (19 numarası atlanmış)
- Tuş atama: tek tuş, makro, multimedya
- Makro: kayıt, gecikme, döngü sayısı, sıralama
- G1-G5, M1-M4, MR, Rec tuşları ve ses tekerleği klavyede fiziksel olarak var, ama Main.ini'de tanımlı
  değiller. Stok program M slotlarının ışığını yazılımdan ayarlatmıyor.
- Efektler: klavye FN ile 18 efekt sunuyor (`0x01`-`0x12`). Programın 19. seçeneği "Sahil" (`0x14`) bir efekt
  değil, tuş başına renk modu (klavyede M tuşlarıyla açılıyor). Eşleme tablosu [KLAVYE.md](KLAVYE.md)'de.
- Stok programda yan LED, logo, ses tekerleği ve Win kilidi ayarı yok; bunlar sadece FN ile değişiyor.

## Topluluk durumu

- OpenRGB: `0C45:5004` **"EVision Keyboard" (V1)** olarak destekleniyor. Protokolü buradaki kayıtlarla
  birebir uyuşuyor. Ayrıntılar ve V2 ipuçları (canlı mod, renk setleri) [PROTOKOL.md](PROTOKOL.md)'de.
- SonixQMK: SN32F248B destekleniyor. Bu kart = `redragon/k582` tanımı + 1 satır; Redragon K586'nın stok
  firmware'i pin ayarlarında bununla birebir aynı. Bkz. [YOL2_ARASTIRMA.md](YOL2_ARASTIRMA.md). Klavye tanımı
  SonixQMK'ye gönderildi (PR #507).

## Bilinenler ve açık konular

Stok firmware (Yol 1):

- Okumalar `0x01` / `0x02` olmadan çalışıyor. Ayar alanının tamamı haritalandı: 3 profil ışık bloğu,
  3 tuş tablosu, M1-M4 renk setleri (M2-M4 = `0x10` adresi 0x200 / 0x400 / 0x600). Tuş tablosu LED
  ızgarasıyla aynı. Ayrıntılar [PROTOKOL.md](PROTOKOL.md)'de.
- `0x11` ile M1-M4 renk setlerine yazma çalışıyor ve kalıcı: **`0x11` flash'a yazıyor** (`0x02` olmadan da).
- Firmware incelendi (capstone, Ghidra): USB komut tablosunun tamamı, flash düzeni, fabrika ayarına dönüş
  rutini, FN katmanı, `05 xx` işlevleri, iki makro biçimi (yazılım `0xAF00`, Rec `0xCB00`), profil bloğunun
  alanları (parlaklık / hız 0-5, yön, renk döngüsü, yan LED modu / hızı / rengi). **Canlı mod yok.**
  Ayrıntılar [PROTOKOL.md](PROTOKOL.md) → Firmware analizi.
- Arayüzdeki "Klavyeye yaz" sadece değişen LED'leri, flash sayfa döngüsünü en aza indiren planla yazar
  (rastgele düzenlerde %39 daha az), onaydan önce kaç sayfa yazılacağını gösterir ve aşınma defteri tutar.
- Açık: profil ayarlarını (`0x06`) ve makroları (`0x09` / `0x0A`) klavyeye yazmak denenmedi. G1-G5
  makrolarının yeri bilinmiyor (ayar alanında yok). Kayıt rehberindeki bazı kayıtlar alınmadı.

QMK (Yol 2):

- Bootloader'a yazılımdan giriliyor; bilgi okuma (SN32F24xB, CS0, sağlama toplamı) ve çıkış çalışıyor.
  Stoktan girildiğinde bootloader var olan bağlantıyı devralıyor (`7040` ayrı görünmüyor).
- QMK yükleme, QMK'dan yeniden yükleme ve stoka dönüş klavyede denendi ve doğrulandı.
- Yan LED sırası, NUM / CAP / SCR / WIN göstergeleri (ayrı pinler B12-B15) ve tek renkli beyaz üst sıra
  LED'leri canlı modla eşlendi. Logo kontrol edilemiyor. Ayrıntı [YOL2_ARASTIRMA.md](YOL2_ARASTIRMA.md) →
  Donanım haritası → Diğer.
