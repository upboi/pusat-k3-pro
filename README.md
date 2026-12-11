# Monster Pusat K3 Pro için açık kaynak yazılım

**Monster Pusat K3 Pro** mekanik klavyenin orijinal ayar programının (driver / yazılım) yerine geçen ücretsiz,
açık kaynak, hızlı bir Windows programı. Tuş başına RGB renkleri, desenler, makrolar; isteyene QMK firmware'i
ile League of Legends maçına ve çalan müziğe tepki veren ışıklar.

> **Resmi değildir.** Monster Notebook ile bir bağlantısı yoktur, onlar tarafından desteklenmez. Kendi
> sorumluluğunuzda kullanın. Monster ve Pusat, Monster Notebook'un markalarıdır.

Bu proje baştan sona Anthropic'in yapay zekâsı **Claude** ile yapıldı; ayrıntısı [aşağıda](#claude-ile-yapıldı).

## Ne yapıyor

Program iki şekilde çalışır. Klavyeye bir şey yüklemeden kullanmaya başlayabilirsiniz.

### 1. Klavyenin kendi firmware'iyle (kurulumsuz)

- **M1-M4 için tuş başına renk düzenleyici:** fırça, silgi, damlalık, hazır ve son renkler, hepsini boya /
  söndür, geri al (Ctrl+Z).
- **Desenler:** gradyan, gökkuşağı, 8 tema, tuş grupları; 4 yön, "sadece yanan tuşlar" seçeneği.
- **Klavyeye yaz:** önce klavyedeki seti yedekler, sadece değişen tuşları yazar (flash'ı az yorar), sonra
  geri okuyup doğrular. Klavyeye sadece siz "Klavyeye yaz" deyince yazılır.
- **Makro düzenleyici:** tuşlara basarak kayıt, olay listesi düzenleme. (Makroyu klavyeye yazmak henüz yok.)
- Klavyenin kendi 19 efekti her zamanki gibi klavyeden FN tuşlarıyla seçilir.

### 2. QMK firmware'iyle (ileri seviye)

Klavyeye açık kaynak [QMK](https://qmk.fm) firmware'i kurulum sihirbazıyla yüklenirse
([aşağıda](#qmk-kurulumu-isteğe-bağlı)):

- **5 tasarım klavyede kayıtlı:** M1-M4 ve MR tuşlarıyla seçilir, seçili olana tekrar basınca efekte döner.
- **43 efekt**, Türkçe adları ve açıklamalarıyla; hız, renk, parlaklık kaydırıcıları.
- **Canlı ışıklar** (sadece klavyenin belleğine yazılır, flash'ı hiç yormaz):
  - **League of Legends:** maç başlayınca kendiliğinden açılır. F1-F12 canınızı gösterir (ölünce yeniden
    doğma süresini), numpad mananızı; harcanmamış yetenek puanında Q W E R yanar. Kill, ejderha, Baron gibi
    olaylarda klavye yanıp söner; zaferde mavi, yenilgide kırmızı. Riot'un resmi yerel API'sini kullanır,
    oyuna dokunmaz.
  - **Müzik:** çalan sesi analiz edip klavyeye ekolayzer çizer.
  - Hangi M'nin hangi kaynağa bağlı olduğu programın **Ayarlar** bölümünden değişir.
  - Canlı ışıklar sadece QMK'da var. QMK yoksa bu seçenekler programda görünmez, klavyeye hiçbir şey
    gönderilmez.
- FN basılıyken sadece FN ile işe yarayan tuşlar yanar; tuşa basılmayınca ışıklar 30 dakikada söner.
- Program sistem tepsisinde çalışır, isterseniz Windows'la başlar.

## İndirme ve kurulum

Sürümler sayfasında iki zip var. Sıra şöyle:

1. **`PusatK3-….zip`: program.** Herkes önce bunu kurar ve bir kez açar.
2. **`PusatK3-QMK-Kurulum-….zip`: QMK kurulum sihirbazı.** İsteğe bağlı, programdan sonra; sadece canlı ışık
   isteyenler için. QMK'nın canlı ışıkları, tasarımları ve efektleri programdan yönetilir.

### Program

GitHub'ı hiç kullanmamış olsanız da kolay:

1. **[Releases (sürümler) sayfasını açın](../../releases/latest).** Bu sayfanın sağında da "Releases" başlığı
   altında bir bağlantı var.
2. **Assets** başlığının altındaki `PusatK3-....zip` dosyasına tıklayıp indirin.
3. İndirilen zip'e sağ tıklayın → **Tümünü ayıkla** → bir klasör seçin (ör. `C:\PusatK3`).
4. Monster'ın orijinal programı açıksa kapatın (saat yanındaki tepsiden de).
5. Klasördeki **`pusat-k3.exe`**'ye çift tıklayın.
6. Windows **"Windows bilgisayarınızı korudu"** derse **Ek bilgi** → **Yine de çalıştır**'a tıklayın. Bu
   uyarı, program dijital imzalı olmadığı için çıkar (imza sertifikası ücretli); kodun tamamı bu sayfada açık.

Notlar:

- Kurulum yok. Silmek için klasörü silmeniz yeterli. Ayarlar ve yedekler
  `%APPDATA%\local.pusat-k3.ayar` klasöründe.
- Pencereyi kapatınca program kapanmaz, saat yanındaki tepsiye iner. Tamamen çıkmak için tepsideki simgeye
  sağ tıklayın → **Çık**.
- Windows 10 / 11 gerekir. Windows 10'da program açılmazsa Microsoft'un "WebView2 Runtime"ını kurun
  (Windows 11'de hazır gelir).

### QMK kurulumu (isteğe bağlı)

**İleri seviye ve deneysel:** şimdilik sadece bir klavyede denendi. Klavyeye yeni firmware yüklemek garantiyi
etkileyebilir; çok küçük bir ihtimalle (yazma sırasında kablo çıkarsa) klavyeyi kurtarmak için kasayı açmak
gerekebilir. Orijinal yazılıma her zaman aynı sihirbazla dönebilirsiniz.

Önce yukarıdaki programı kurup bir kez açmış olun.

1. Sürümler sayfasından `PusatK3-QMK-Kurulum-....zip`'i indirip ayıklayın.
2. [Monster'ın destek sayfasından](https://support.monsternotebook.com/tr/product/pusat-k3-pro-mekanik-oyuncu-klavyesi/drivers-and-downloads/) "Sürücüler" altındaki **K3 Pro Mekanik Oyuncu Klavyesi**
   paketini indirin (`pusatk3driver.zip`). **Ayıklamanız, kurmanız ya da çalıştırmanız gerekmez**: sihirbaz
   zip'in içindeki `Upgrade Package.exe`'den sadece fabrika yazılımını okur (orijinal yazılıma dönüş için).
3. Pusat K3 programı ve Monster'ın programı açıksa kapatın (tepsideki simge → **Çık**).
4. **`qmk-kurulum.exe`**'ye çift tıklayın. Monster'ın zip'ini İndirilenler klasöründe kendisi bulur;
   bulamazsa bir dosya seçme penceresi açar, zip'i seçersiniz.
5. Özeti okuyup **KUR** yazın. Klavye yaklaşık 20 saniye çalışmaz; sihirbaz kontrol eder, yazar, doğrular ve
   klavyeyi QMK ile açar.

Ayrıntılar, orijinal yazılıma dönüş ve QMK'dayken FN tuşları: [docs/QMK_KURULUM.md](docs/QMK_KURULUM.md).

## Claude ile yapıldı

Bu projenin tamamı **Claude** (Anthropic) ile, Claude Code üzerinden yapıldı: klavyenin USB protokolünü
çözmek, orijinal firmware'i incelemek, Rust çekirdeği ve arayüzü yazmak, klavyeye QMK'yı taşımak ve bu sayfa.
Klavyenin başında test eden, ne istediğini söyleyen ve kararları veren bir insan vardı; kodun neredeyse
tamamını Claude yazdı.

[`docs/`](docs/) klasöründeki notlar bu çalışma sırasında tutuldu. Protokolü ve klavyenin içini merak edenler
için ayrıntılı bir kaynak.

## Değiştirmek isteyenler için

Kodu istediğiniz gibi değiştirebilir, paylaşabilirsiniz. Klavyeye bir şey gönderen bir değişiklik
yapmadan önce **[docs/GUVENLIK.md](docs/GUVENLIK.md)**'yi okuyun.

| Klasör | İçerik |
|---|---|
| `crates/pusat-core` | Klavyeyle konuşan çekirdek (Rust, `hidapi`): stok protokol, QMK canlı mod, makrolar |
| `crates/pusat-cli` | QMK kurulum sihirbazı (`qmk-kurulum.exe`) ve komut satırı aracı (`pusat.exe`: okuma, test, QMK yükleme) |
| `app/` | Arayüz (Tauri): `app/ui` düz HTML / CSS / JS, `app/src-tauri` Rust tarafı |
| `qmk/` | QMK klavye tanımı ve SonixQMK sürücü yamaları |
| `tools/` | Firmware çıkarma, USB kaydı okuma, QMK derleme (WSL) |
| `docs/` | Protokol, donanım, QMK araştırması, geliştirme notları |

Derleme: [Rust](https://rustup.rs) ve `cargo install tauri-cli` kurulu olmalı; Node.js gerekmez.

```
cargo build --release -p pusat-cli          # target/release/qmk-kurulum.exe ve pusat.exe
cd app/src-tauri && cargo tauri build       # target/release/pusat-k3.exe
```

**Başka bir oyun eklemek** (CS2, Dota 2...) için `app/src-tauri/src/lol.rs` örnek alınabilir: kaynak bir
tasarımın üstüne kare çizer, `kaynak.rs` onu seçili M'ye bağlar. Sadece oyunun resmi API'sini (ör. CS2 / Dota 2
Game State Integration), ekran görüntüsünü ya da sesi kullanın; oyunun belleğine ya da sürecine dokunmak
anti-cheat yasağı yedirir (bkz. [GUVENLIK.md](docs/GUVENLIK.md)).

QMK firmware'ini derlemek için (WSL): `tools/yol2/wsl_kur.sh` bir kez, sonra
`tools/yol2/wsl_derle.sh pusat/k3pro pusat`. Klavye tanımı SonixQMK'ye de gönderildi
([PR #507](https://github.com/SonixQMK/qmk_firmware/pull/507)).

## Lisans

Kod [MIT](LICENSE) lisanslı: dilediğiniz gibi kullanın, değiştirin, dağıtın. `qmk/` klasörü QMK'nin şartı
gereği [GPL-2.0-or-later](qmk/LICENSE).
