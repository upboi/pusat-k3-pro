# USB Kayıt Rehberi (Protokol Keşfi)

Amaç: orijinal Monster programı klavyeye ayar gönderirken USB trafiğini kaydetmek. Her kayıtta tek bir
konu değişir; böylece hangi baytın neyi değiştirdiği kolayca görülür. Stok protokolünün çözülen kısmı:
[PROTOKOL.md](PROTOKOL.md). Benzer bir klavyenin protokolünü çözmek isteyenler aynı yolu izleyebilir.

## ⚠️ Önce bunları okuyun

- **Kayıt sırasında şifre yazmayın.** Kayıt, klavyede bastığınız her tuşu da yakalar. Kayıt açıkken orijinal
  programı sadece fareyle kullanın. Kayıtları kimseyle paylaşmayın (bu depoda da yoklar).
- **`Upgrade Package.exe`'yi asla çalıştırmayın.** O, firmware yükleyicisi.
- Orijinal program dışındaki RGB / klavye yazılımlarını kayıt boyunca kapatın.

## Kurulum (bir kere)

1. [wireshark.org](https://www.wireshark.org/download.html) adresinden Wireshark'ı indirin.
   Kurulumda **"Install USBPcap"** kutusunu işaretleyin. Kurulum bitince bilgisayarı yeniden başlatın.
2. Wireshark'ı açın. Arayüz listesinde `USBPcap1`, `USBPcap2`... görünür.
3. Klavyenin hangisinde olduğunu bulun: her birinin yanındaki ⚙️ simgesine tıklayın. Açılan cihaz ağacında
   klavyeyi (SONiX / USB Composite Device, `0C45:5004`) gördüğünüz arayüz doğru olan. Komut satırından:
   `USBPcapCMD.exe --extcap-interface '\\.\USBPcapN' --extcap-config`. Arayüzler Aygıt Yöneticisi'ndeki
   `VID_0C45&PID_5004` MI_00 / MI_01 COL01-04 ile uyuşmalı.
4. O ⚙️ penceresinde:
   - Sadece klavyeyi seçin (fare ve diğer cihazları kaydetmeyin, gürültü olmasın).
   - **"Inject already connected devices descriptors into capture data"** seçeneğini açın.

Klavye kablosu başka bir porta takılırsa USBPcap numarası değişebilir; kayıttan önce `pusat liste` ve
USBPcap arayüzü yeniden kontrol edilir.

## Kayıt yöntemi

- Her madde için ayrı bir kayıt: **Başlat → adımları yap → Durdur → Farklı Kaydet** (`.pcapng`).
- Adımlar arasında **3 saniye bekleyin**, paketler gruplar halinde ayrışsın.
- Her kayıtta yaptıklarınızı sırasıyla bir not dosyasına yazın. Bir şey listeden farklı gittiyse onu da
  not edin.
- Komut satırından kayıt (Git Bash, süre dolunca kendisi durur):
  `MSYS_NO_PATHCONV=1 "/c/Program Files/Wireshark/tshark.exe" -i '\\.\USBPcap5' -a duration:240 -w '<klasör>\<ad>.pcapng'`.
  Başladığını "Capturing on" satırı ve büyüyen dosya gösterir. Arka planda çalıştırılacaksa ayrı bir
  süreç olarak başlatılmalı; aynı kabukta `&` ile arka plana atılınca dosya oluşmayabiliyor.
- Kayıtları okumak için: `py -I tools/pcap_ozet.py <ad>.pcapng`.

### Ayırt edilebilir renkler

Renk seçerken, renk penceresinde "Özel renk tanımla" kısmından elle değer girin:

- **Renk A:** Kırmızı `17`, Yeşil `34`, Mavi `51` (hex `11 22 33`)
- **Renk B:** Kırmızı `170`, Yeşil `187`, Mavi `204` (hex `AA BB CC`)

Bu değerler paketlerin içinde hemen göze çarpar. Elle değer girilemiyorsa saf kırmızı, yeşil ve mavi
seçip not edin.

## Alınan kayıtlar

| Kayıt | Sonuç |
|---|---|
| `07_renk` | ✅ Paket biçimi, sağlama toplamı, efekt (adres 00) ve renk (adres 04-05) parametreleri. Bkz. [PROTOKOL.md](PROTOKOL.md) |
| `08_tus_rengi` | ✅ Tuş başına renk tamponu (`0x11`, 432 bayt, LED = satır×20+sütun), tek tuş anında yazma, M1'e basınca gelen `03 01 04` olayı, `0x03` yetenek ve `0x05` ayar okuma (3 profil bloğu, tuş atama tablosu 0x80'den) |

Parlaklık, hız ve yön (`04`-`06`) OpenRGB'den ve firmware analizinden biliniyor. Listedeki diğer kayıtlar
alınmadı; özellikle `09`, `10` (tuş atama, makro) ve `11`, `12` (M / G tuşlarına basınca klavyenin PC'ye
ne gönderdiği) stok protokolündeki açık konuları kapatır.

## Kayıt listesi

| Dosya | Program açık mı? | Adımlar |
|---|---|---|
| `00_baglanti` | Kapalı | Kaydı başlat → klavyeyi çıkar, 3 sn bekle, tak → 5 sn bekle → orijinal programı aç → 10 sn bekle → programı kapat |
| `01_profil` | Açık | Profil2 → Uygula → Profil3 → Uygula → Profil1 → Uygula |
| `02_isik_ac_kapa` | Açık | Işık kutusunu kapat → Uygula → aç → Uygula |
| `03_efektler` | Açık | Efekt listesindeki **her** efekti sırayla seç ve her birinde Uygula'ya bas (aralarda 3 sn) |
| `04_parlaklik` | Açık | Parlaklık en düşük → Uygula → en yüksek → Uygula → orta → Uygula |
| `05_hiz` | Açık | Hız en düşük → Uygula → en yüksek → Uygula → orta → Uygula |
| `06_yon` | Açık | Yönü olan bir efekt seç → sol → Uygula → sağ → Uygula |
| `07_renk` | Açık | "Normally on" (sabit) efekt → Renk A → Uygula → Renk B → Uygula |
| `08_tus_rengi` | Açık | Efekt listesinde **"Sahil"**i seç (programın tuş başına renk modu), şablon kutusunda hangisinin seçili olduğunu not et → sadece **Esc**'yi Renk A yap → Uygula → **A** tuşunu Renk B yap → Uygula → 3 sn → klavyede **M1**'e bas, ne göründüğünü not et. ⚠️ M1'deki desen silinir; önce fotoğrafını çekin |
| `09_tus_atama` | Açık | CapsLock'u Sol Ctrl yap → Uygula → geri CapsLock yap → Uygula → F1'e medya "Ses Aç" ata → Uygula → F1'i geri al → Uygula |
| `10_makro` | Açık | Makro oluştur: adı `test1`, içerik A bas/bırak, B bas/bırak (gecikme 100 ms), döngü 1 → F2'ye ata → Uygula → atamayı kaldır → Uygula |
| `11_ozel_tuslar_kapali` | **Kapalı** | Sırayla, aralarda 3 sn: M1, M2, M3, M4, M1 → G1, G2, G3, G4, G5 → numpad üstündeki 4 multimedya tuşu, soldan sağa (müzik açılıp kapanabilir, sorun değil) → ses tekerleği yukarı 3 tık, aşağı 3 tık → tekerleğe basma (varsa) → MR'a bas, bekle, tekrar MR (kayıt modundan çık) |
| `12_ozel_tuslar_acik` | Açık | `11` ile aynı adımlar. Ekranda bir şey değişiyor mu (profil, ışık ayarı), not et |
| `13_fn_tuslari` | Açık | Sırayla, aralarda 3 sn: FN+↑, FN+↓, FN+←, FN+→, FN+`-`(▲), FN+`*`(▼), FN+INS (3 kez), FN+PAUSE, FN+SCRLK, FN+Sol WIN (2 kez), tekerleğe bas (2 kez). Programın ekranında bir şey değiştiyse not et. **FN+PRTSC'ye basma** (her şeyi sıfırlar). Liste: [KLAVYE.md](KLAVYE.md) |
| `14_varsayilan` | Açık | Varsayılanı Geri Yükle (ayarlar sıfırlanır, sorun değil) |
