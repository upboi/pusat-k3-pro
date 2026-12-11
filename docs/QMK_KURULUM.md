# QMK kurulumu

Klavyenin kendi firmware'i yerine açık kaynak QMK firmware'ini yükler. Canlı ışıklar (LoL, müzik), klavyede
kayıtlı 5 tasarım ve 43 efekt bununla gelir. İsteğe bağlı: Pusat K3 programı QMK olmadan da çalışır (renk
düzenleyici, desenler, makrolar).

## Önce okuyun

- **Deneysel:** şimdiye kadar sadece bir klavyede denendi. Sihirbaz, klavyenizdeki yazılımın bu projede
  incelenenle bayt bayt aynı olduğunu kontrol eder; aynı değilse hiçbir şey yazmadan durur.
- Klavyeye yeni firmware yüklemek **garantiyi etkileyebilir**.
- En kötü durumda (yazma sırasında kablo çıkarsa ya da elektrik kesilirse) klavyeyi kurtarmak için kasayı
  açıp bir pini kısa devre etmek gerekir. Risk küçük ama sıfır değil.
- Orijinal Monster yazılımına her zaman aynı sihirbazla dönebilirsiniz.

## Gerekenler

- **Önce Pusat K3 programı** (sürümler sayfasındaki `PusatK3-….zip`): kurup bir kez açın. QMK'nın canlı
  ışıkları, tasarımları ve efektleri programdan yönetilir; sihirbaz da işi bitince programı açar.
- Sürümler (Releases) sayfasındaki **`PusatK3-QMK-Kurulum-….zip`**. Zip'e sağ tıklayın → **Tümünü ayıkla**.
- Monster'ın resmi sürücü paketi: [Monster'ın destek sayfasında](https://support.monsternotebook.com/tr/product/pusat-k3-pro-mekanik-oyuncu-klavyesi/drivers-and-downloads/) "Sürücüler" altındaki
  **K3 Pro Mekanik Oyuncu Klavyesi** (`pusatk3driver.zip`). İndirmeniz yeterli: **ayıklamanız, kurmanız ya da
  çalıştırmanız gerekmez.** Zip'te iki dosya var: Monster'ın ayar programının kurulumu ve firmware yükleyicisi
  `Upgrade Package.exe`. Sihirbaz sadece ikincisinin içindeki fabrika yazılımını okur. Orijinal yazılıma dönüş
  yolunu hazır tutmak için gerekiyor; Monster'ın dosyası olduğu için biz dağıtamıyoruz. Sadece ilk kurulumda
  istenir.
- Monster'ın programı ve Pusat K3 programı kapalı olsun (saat yanındaki simge → sağ tık → **Çık**).

## Kurulum

1. Klasördeki **`qmk-kurulum.exe`**'ye çift tıklayın. Windows "bilgisayarınızı korudu" derse **Ek bilgi** →
   **Yine de çalıştır**.
2. Sihirbaz klavyeyi bulur ve QMK dosyasını kontrol eder.
3. Monster'ın zip'ini (ayıkladıysanız `Upgrade Package.exe`'yi) İndirilenler klasöründe ve kendi klasöründe
   kendisi arar. Bulamazsa **Enter**'a bastığınızda bir dosya seçme penceresi açılır: zip'i seçin. (Dosyayı
   sihirbazın penceresine sürükleyip Enter'a basmak da olur.)
4. Klavyenin ayarlarını yedekler (sadece okur) ve ne yapacağını özetler.
5. **KUR** yazıp Enter'a basın. Bundan sonra yaklaşık 20 saniye klavye çalışmaz; bir şey yazmanız
   gerekmez. Sihirbaz:
   - klavyeyi yükleme moduna alır,
   - içindeki yazılımın beklenenle aynı olduğunu kontrol eder (değilse hiçbir şey yazmadan klavyeyi eski
     haline döndürür),
   - QMK'yı yazar ve doğrular,
   - klavyeyi QMK ile yeniden açar, Pusat K3 programını da açar.

Bu sırada USB kablosuna dokunmayın, bilgisayarı kapatmayın. Bir hata çıkarsa pencere söylemedikçe klavyeyi
çıkarmayın: sihirbaz yazmayı kendisi tekrar dener; kapanırsa, yeniden açtığınızda kaldığı yerden sürdürür.

## QMK'dayken

- Pusat K3 programı QMK'yı kendisi tanır. "Efektler" sekmesi, "Klavyede canlı göster", "Klavyeye kaydet" ve
  Ayarlar'daki LoL / müzik seçenekleri sadece QMK'da görünür.
- **FN + PrtSc:** QMK ayarlarını sıfırlar.
- **FN + Esc:** klavyeyi yükleme moduna alır (sihirbaz bunu kendisi yapar, elle gerekmez). Yanlışlıkla
  basarsanız klavyeyi çıkarıp takın ya da sihirbazı açın; klavyeyi normale döndürür.
- FN basılıyken sadece FN ile işe yarayan tuşlar yanar. Tam liste: `qmk\keyboards\pusat\k3pro\katmanlar.h`.

## Orijinal yazılıma dönüş ve QMK'yı yeniden yükleme

Sihirbazı yeniden açın. Klavyede QMK olduğunu görür ve sorar:

- **1:** QMK'yı yeniden yükler (ör. yeni bir sürüm çıktığında). Klavyede kayıtlı tasarımlar ve efekt
  ayarları sıfırlanır; tasarımlar programdaki **Hepsini kaydet** ile geri gelir.
- **2:** orijinal Monster yazılımına döner (**STOK** yazarak onaylanır). Kurulumda alınan ayar yedeğiniz geri
  yazılır; klavye QMK'dan önceki haline döner.

Yedekler ve sihirbazın kaydı `%APPDATA%\local.pusat-k3.ayar\qmk-kurulum\` klasöründe. Bu klasörü silmeyin:
orijinal yazılıma dönüşte ayarlarınız buradan gelir.

## Geliştiriciler için: komut satırı aracı

`pusat.exe`, sihirbazın yaptığını adım adım ve her adımda ayrı onay koduyla yapar. Kendi derlediğiniz bir QMK
imajını yüklemek için bu gerekir; sihirbaz sadece yayınlanan imajları yazar. Kaynaktan derlenir
(`cargo build --release -p pusat-cli`) ve deponun kök klasöründen çalıştırılır. Dosyaları `re\` altında arar:

- `re\firmware\firmware.bin`: fabrika imajı.
  `py -I tools\extract_firmware.py "...\Upgrade Package.exe" re\firmware` ile çıkarılır.
- `re\yol2\derleme\*.bin`: QMK imajları (`tools/yol2/wsl_derle.sh` çıktısı). Sadece bu klasördekiler yazılır.

Stoktan QMK'ya (bootloader'dayken klavye çalışmaz; sonraki komutlar için Ekran Klavyesi: `osk`):

```
pusat bootloader hazirla              # ayar yedeği + onay kodu; "!" ile başlayan uyarı varsa durun
pusat bootloader gonder --kod <kod>   # bootloader'a geçer
pusat bootloader bilgi                # "✓ hazırlıkta hesaplanan değerle aynı" görmelisiniz; yoksa cik ve durun
pusat bootloader yukle --dosya re\yol2\derleme\<imaj>.bin              # denetim + onay kodu
pusat bootloader yukle --dosya re\yol2\derleme\<imaj>.bin --kod <kod>  # yazar ve doğrular
pusat bootloader cik
```

İsteğe bağlı prova (içerik değişmez): `bilgi`'den sonra `yukle --stok` (önce kodsuz, sonra kodlu) ve `cik`.
QMK'dan: `hazirla` + `gonder` (ya da FN + Esc), sonra `yukle` ve `cik`. Stoka dönüş: `yukle --stok --donus`
(fabrika imajı + son `hazirla` yedeğinin ayarları).
