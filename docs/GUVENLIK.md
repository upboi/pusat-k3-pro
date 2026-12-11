# Güvenlik kuralları

Bu proje geliştirilirken uyulan kurallar. Kodu değiştirecekseniz (elle ya da bir yapay zekâyla) bunlara uyun:
bir klavyeyi kullanılmaz hale getirmenin en kısa yolu bunları çiğnemek.

## Klavyeye yazma

- **Arayüz uygulaması ISP / bootloader / firmware güncelleme komutlarını hiç göndermez.** Bunlardan biri,
  feature report `AA 55 A5 5A FF 00 33 CC`, stok firmware'i ROM bootloader'a atlatır.
  - Stok firmware bunu sadece **arayüz 0**'dan kabul ediyor. Uygulama arayüz 1'i kullanıyor, yanlışlıkla
    tetikleyemez.
  - Bootloader ve flash yazma işleri sadece `pusat-cli` paketinde: komut satırı aracı
    (`bootloader.rs`, her adımda ayrı onay kodu) ve QMK kurulum sihirbazı (`kurulum.rs`, aşağıda). Arayüz
    uygulaması bu pakete bağlı değil, o koda erişemez.
- **Fabrika kopyaları korunur:** stok firmware `0xA000`-`0xD3FF` arasına yazmaya izin veriyor. Bu aralık
  FN + PRTSC'nin kullandığı fabrika kopyalarını (`0xCF00`-`0xD3FF`) da içeriyor. Bu bölgeye asla yazılmaz.
  `0x04` (başlık yazma) asla gönderilmez. Bkz. `PROTOKOL.md` → Firmware analizi.
- Çekirdek (`pusat-core`) stok firmware'de sadece M1-M4 renk setlerine yazabilir (`renk_yazma_denetle`).
  `0x06` (ayar / tuş tablosu) yazması yok.
- **FN tuşu (`05 02 02`, satır 5, sütun 5) hiçbir profilde başka bir şeye atanmaz.** FN katmanı program
  flash'ında, değiştirilemiyor; ama FN tuşu tablodan çıkarsa FN + PRTSC kurtarması da gider.
- **Yeni bir komutu klavyeye ilk kez göndermeden önce** neyi değiştireceğini ve nasıl geri alınacağını bilin.
  Yanlış bir tuş ataması klavyeyi kullanılmaz hale getirebilir. Yedek klavye ya da Ekran Klavyesi (`osk`)
  hazır olsun.
- Orijinal program açıkken araçlar çalışmayı reddeder (ikisi aynı anda klavyeyle konuşmasın). Sihirbaz Pusat
  K3 programı açıkken de çalışmaz.

## QMK kurulum sihirbazı

- Klavyeye bir şey gönderilmeden önce her şey hazır ve denetlenmiş olur:
  - QMK imajı sadece bilinenlerden biri olabilir (SHA-256 listesi `BILINEN_QMK`); boyu, vektör tablosu ve
    USB kimliği (`0C45:5104`) ayrıca denetlenir.
  - Fabrika imajı Monster'ın paketinden okunur (paket çalıştırılmaz); SHA-256'sı bilinen değer olmalı.
  - Klavyenin ayarları yedeklenir; başlığı fabrika imajındakiyle aynı olmalı.
- Stoktan gelince bootloader'daki 64 KB toplamı, fabrika imajı + yedeklenen ayarlarla aynı olmalı: klavyedeki
  içerik bayt bayt biliniyor demektir ve stoka dönüş onu aynen geri yazar. Tutmazsa hiçbir şey yazılmaz,
  klavye eski haline döndürülür.
- Bootloader'a gönderilebilen komutlar: sürüm, programlama, sağlama toplamı, kullanıcı moduna dönüş. Silme ve
  kod güvenliği (CS) komutları kodda hiç yok; CS0 olmayan çipe yazılmaz.
- Yazma her zaman 64 KB'ın tamamı ve bootloader'ın iki toplamıyla doğrulanır. Doğrulanmayan yazmadan sonra
  klavye normale döndürülmez (eksik flash'la açılan klavyeye yazılımla geri girilemez); iz dosyası kalır ve
  sihirbaz yeniden açılınca aynı imajı yeniden yazar.
- Bootloader'dayken kullanıcıdan hiçbir şey istenmez (klavye çalışmıyor). Yazma sırasında konsola yazılmaz,
  fareyle seçim ve Ctrl+C kapalı.
- `--deneme` bütün denetimleri yapar, klavyeye sadece okuma gönderir.

## Flash aşınması

- Stok firmware'de her yazma flash'a gider. Bir ayarı flash'a yazan komut saniyede birçok kez gönderilmez.
  Yazma planı flash sayfa döngüsünü en aza indirir (`led::yazma_plani`); stok firmware'e otomatik yazma yok,
  sadece kullanıcı "Klavyeye yaz" deyince.
- Canlı efektler (oyun, müzik) sadece QMK'da ve sadece RAM'e yazılır. QMK'da flash'a sadece
  "Klavyeye kaydet" ve FN ile yapılan ayarlar yazılır (ayarlar 3 sn boşta kalınca bir kez).

## Oyunlar ve anti-cheat

- Oyun belleği okunmaz / yazılmaz, oyun sürecine hiçbir şey enjekte edilmez.
- Sadece resmi API'ler (LoL Live Client Data API; ileride CS2 / Dota 2 Game State Integration), ekran
  yakalama ve ses analizi kullanılır.

## Üreticinin dosyaları

- Monster'ın programı, sürücü paketi, kılavuzu ve firmware'i bu depoda yok ve dağıtılmaz.
- Fabrika firmware'i herkes kendi bilgisayarında, Monster'ın resmi güncelleme paketinden okur: sihirbaz
  `%APPDATA%\local.pusat-k3.ayar\qmk-kurulum\` içine, geliştirici aracı (`tools/extract_firmware.py`) `re/`
  altına. Depoya eklenmez, dağıtılmaz.
- `Upgrade Package.exe` (Monster'ın firmware yükleyicisi) bu projede hiç çalıştırılmadı.
