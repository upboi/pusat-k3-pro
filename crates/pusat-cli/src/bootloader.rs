//! Bootloader işleri: stok firmware'i ya da QMK'yı ROM bootloader'a geçirmek, bootloader'da bilgi okumak,
//! flash'a yazmak (QMK ya da stok imaj) ve doğrulamak.
//!
//! **Bu modül bilerek sadece `pusat-cli` paketinde:** komut satırı aracı ve QMK kurulum sihirbazı
//! (`crate::kurulum`). Arayüz uygulaması `pusat-core`'u kullanıyor; buradaki hiçbir şeye erişemez. Kurallar:
//! `docs/GUVENLIK.md`.
//!
//! Akış (kullanıcı klavye başındayken, her adım ayrı onayla):
//! 1. `pusat bootloader hazirla`: taze yedek (`0x03` + `0x05` okuması), beklenen sağlama toplamı,
//!    tek kullanımlık onay kodu. Klavyeye sadece okuma gönderir.
//! 2. `pusat bootloader gonder --kod NNNN`: sihirli diziyi arayüz 0'a feature report olarak gönderir.
//!    Stok firmware flash'a dokunmadan ROM bootloader'a atlar (`0x1D0C` → `0x164`).
//! 3. `pusat bootloader bilgi`: çip, kod güvenliği (CS), flash sağlama toplamı. Sadece okur.
//! 4. `pusat bootloader cik`: kullanıcı moduna (stok firmware) dön. Olmazsa çıkar-tak.
//!
//! Yükleme (Yol 2, flash'a yazar; `docs/YOL2_ARASTIRMA.md` → Yükleme aracı):
//! - `pusat bootloader yukle --stok | --dosya <qmk.bin>`: imajı denetler, onay kodu verir. Klavyeye bir şey
//!   göndermez.
//! - `... --kod NNNN`: klavye bootloader'dayken yazar, bootloader'ın toplamıyla doğrular. Kendisi çıkmaz;
//!   doğrulanmamış bir yazmadan sonra `cik` reddeder (bozuk flash'la açılış = BOOT pini gerekir).
//!
//! Bootloader'a gönderilebilen komutlar [`BootKomutu`] ile sınırlı: sürüm, programlama (sadece `yukle`),
//! sağlama toplamı, kullanıcı moduna dönüş. Silme (`0x04`) ve güvenlik seviyesi (`0x03`) komutları burada
//! **hiç yok**.

use std::error::Error;
use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use hidapi::{HidApi, HidDevice};
use pusat_core::cihaz::{ORIJINAL_PROGRAM, PID, VID, orijinal_program_acik};
use pusat_core::{Alan, Klavye};

pub(crate) type Sonuc<T = ()> = Result<T, Box<dyn Error>>;

/// SN32F24xB ROM bootloader'ının USB kimliği (SonixFlasherC tablosu).
pub(crate) const BOOT_PID: u16 = 0x7040;

/// Stok firmware'i bootloader'a atlatan dizi (`0x5AA555AA`, `0xCC3300FF`, little-endian).
const SIHIRLI: [u8; 8] = [0xAA, 0x55, 0xA5, 0x5A, 0xFF, 0x00, 0x33, 0xCC];

/// Arayüz 0'ın feature raporu ve bootloader raporları: 64 bayt, rapor numarası yok.
pub(crate) const RAPOR: usize = 64;

/// Onay kodunun geçerlilik süresi.
const ONAY_SURESI: Duration = Duration::from_secs(5 * 60);

/// Klavyenin kopup bootloader olarak (ya da tersi) görünmesi için beklenen en uzun süre.
/// İlk seferde Windows sürücü kurabilir, o yüzden cömert.
pub(crate) const GECIS_SURESI: Duration = Duration::from_secs(30);

/// Sihirli diziden sonra `7040`'ın ayrı bir cihaz olarak görünmesi için beklenen süre. Görünmezse bootloader
/// var olan bağlantıyı devralmış demektir (klavye çalışmayı bırakır, Windows hâlâ `5004` görür).
/// SonixFlasherC de böyle çalışıyor: diziden 1 sn sonra aynı tanıtıcıdan devam ediyor.
pub(crate) const DEVRALMA_BEKLEME: Duration = Duration::from_secs(8);

const OKUMALAR: &str = "re/okumalar";
const ONAY_DOSYASI: &str = "re/okumalar/bootloader_onay.txt";
const FABRIKA_IMAJI: &str = "re/firmware/firmware.bin";

/// Ayar alanı (`0x05` adres 0) flash'ta buradan başlıyor; `0x03` başlığı `0xA000`'den.
pub(crate) const AYAR_FLASH: usize = 0xA080;
pub(crate) const AYAR_BOYU: usize = 0x1000;
pub(crate) const BASLIK_FLASH: usize = 0xA000;

/// Fabrika imajının toplamı (Upgrade Package'daki değer). Dosya bozulmuşsa stok imajı kurulmaz.
pub(crate) const FABRIKA_TOPLAMI: u16 = 0x74CC;

/// Bütün kullanıcı flash'ı. Sadece tam boy imaj yazılır: yazmadan sonra bootloader'ın 64 KB toplamı imajın
/// toplamına eşit olmalı, arada bilinmeyen bayt kalmaz.
pub(crate) const FLASH_BOYU: usize = 0x10000;

/// SN32F240B SRAM'i (veri sayfası: `0x2000_0000`-`0x2000_2000`). İmajın ilk sözcüğü (yığın) bunun içinde olmalı.
const RAM: std::ops::RangeInclusive<u32> = 0x2000_0004..=0x2000_2000;

/// QMK imajlarının tek kabul edildiği klasör (`tools/yol2/wsl_derle.sh` çıktısı).
const QMK_KLASORU: &str = "re/yol2/derleme";

/// QMK tanımımızın USB kimliği (`qmk/keyboards/pusat/k3pro`). İmajda bu cihaz tanımlayıcısı yoksa yazılmaz.
pub(crate) const QMK_PID: u16 = 0x5104;

const YUKLEME_ONAYI: &str = "re/okumalar/yukleme_onay.txt";

/// Yazma başlarken oluşur, bootloader toplamı doğrulanınca silinir. Varsa `cik` reddeder.
const YAZMA_IZI: &str = "re/okumalar/yazma_dogrulanmadi.txt";

/// Yükleme onay kodunun geçerlilik süresi.
const YUKLEME_ONAY_SURESI: Duration = Duration::from_secs(15 * 60);

/// Bootloader'a gönderilebilen komutların tamamı. Başka komut gönderilemez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BootKomutu {
    Surum = 0x01,
    /// Programlama: bayt 4 ofset, bayt 8 parça sayısı; ardından 64'er baytlık ham parçalar. SN32F240B'de
    /// ayrı silme komutu yok (SonixFlasherC ve Python sonix-flasher ikisi de atlıyor). Sadece [`yukle`].
    Programla = 0x05,
    SaglamaToplami = 0x06,
    KullaniciModu = 0x07,
}

/// SonixFlasherC'nin biçimi: bayt 0 = komut, bayt 1-2 = `0x55AA` (LE). Cevapta bayt 0-3 =
/// `0x0055AA00 | komut`, bayt 4-7 = `0xFAFAFAFA`.
fn boot_istegi(k: BootKomutu) -> [u8; RAPOR + 1] {
    let mut r = [0u8; RAPOR + 1];
    r[1] = k as u8;
    r[2] = 0xAA;
    r[3] = 0x55;
    r
}

pub(crate) fn sihirli_rapor() -> [u8; RAPOR + 1] {
    let mut r = [0u8; RAPOR + 1];
    r[1..9].copy_from_slice(&SIHIRLI);
    r
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ")
}

fn simdi() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Bütün flash'ın 16 bitlik little-endian kelimelerinin toplamı (bootloader'ın `-i` değeri).
pub(crate) fn saglama_toplami(flash: &[u8]) -> u16 {
    flash.chunks(2).fold(0u16, |t, c| t.wrapping_add(u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)])))
}

pub(crate) fn bootloader_var(api: &HidApi) -> bool {
    api.device_list().any(|d| d.vendor_id() == VID && d.product_id() == BOOT_PID)
}

pub(crate) fn stok_var(api: &HidApi) -> bool {
    api.device_list().any(|d| d.vendor_id() == VID && d.product_id() == PID)
}

/// Arayüz 0'ın klavye koleksiyonu (UsagePage 0x01, Usage 0x06). Tam olarak bir tane olmalı.
pub(crate) fn arayuz0_yolu(api: &HidApi) -> Sonuc<std::ffi::CString> {
    let adaylar: Vec<_> = api
        .device_list()
        .filter(|d| {
            d.vendor_id() == VID
                && d.product_id() == PID
                && d.interface_number() == 0
                && d.usage_page() == 0x01
                && d.usage() == 0x06
        })
        .collect();
    match adaylar.as_slice() {
        [d] => Ok(d.path().to_owned()),
        [] => Err("0C45:5004 arayüz 0 klavye koleksiyonu bulunamadı".into()),
        _ => Err(format!("arayüz 0'da {} klavye koleksiyonu var; hangisi olduğu belirsiz, durdum", adaylar.len()).into()),
    }
}

fn en_son_klasor(onek: &str) -> Option<PathBuf> {
    fs::read_dir(OKUMALAR)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(onek)))
        .max_by_key(|p| klasor_zamani(p))
}

/// Stoktan yapılan son hazırlığın klasörü (`onteste_<zaman>`).
fn en_son_ontest() -> Option<PathBuf> {
    en_son_klasor("onteste_")
}

/// QMK'dan yapılan son hazırlığın klasörü (`qmkten_<zaman>`).
fn en_son_qmkten() -> Option<PathBuf> {
    en_son_klasor("qmkten_")
}

/// `onteste_1796918389` → 1796918389.
fn klasor_zamani(p: &Path) -> u64 {
    p.file_name()
        .and_then(|n| n.to_string_lossy().rsplit('_').next().and_then(|z| z.parse().ok()))
        .unwrap_or(0)
}

fn gunluge_yaz(klasor: &Path, satir: &str) {
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(klasor.join("gunluk.txt")) {
        let _ = writeln!(f, "{} {satir}", simdi());
    }
}

/// Adım 1: yedek, beklenen sağlama toplamı, onay kodu. Klavyeye sadece okuma (`0x03`, `0x05`) gider.
pub fn hazirla(api: &HidApi, klavye_ac: impl FnOnce(&HidApi) -> Sonuc<Klavye>) -> Sonuc {
    if bootloader_var(api) {
        println!("Klavye zaten bootloader'da (0C45:7040). Bilgi: `pusat bootloader bilgi`, dönüş: `pusat bootloader cik`.");
        return Ok(());
    }
    if orijinal_program_acik() {
        return Err(format!("orijinal program ({ORIJINAL_PROGRAM}) açık. Önce onu kapat (sistem tepsisinden de).").into());
    }
    if !Path::new(FABRIKA_IMAJI).is_file() {
        return Err(format!("{FABRIKA_IMAJI} yok. Aracı proje klasöründen çalıştır.").into());
    }
    if qmk_var(api) {
        return qmk_hazirla(api);
    }
    let yol = arayuz0_yolu(api)?;

    // Taze yedek.
    let k = klavye_ac(api)?;
    let baslik = k.yetenekleri_oku()?;
    let (ayar, hata) = k.alan_oku(Alan::Ayar, 0, AYAR_BOYU);
    if let Some(e) = hata {
        return Err(format!("ayar alanı eksik okundu ({} / {AYAR_BOYU} bayt): {e}. Durdum.", ayar.len()).into());
    }
    drop(k);

    let zaman = simdi();
    let klasor = Path::new(OKUMALAR).join(format!("onteste_{zaman}"));
    fs::create_dir_all(&klasor)?;
    fs::write(klasor.join("yetenek_0000_002c.bin"), &baslik)?;
    fs::write(klasor.join("ayar_0000_1000.bin"), &ayar)?;

    // Beklenen sağlama toplamı: fabrika imajı + şu anki ayar alanı.
    let mut flash = fs::read(FABRIKA_IMAJI)?;
    if flash.len() != 0x10000 {
        return Err(format!("{FABRIKA_IMAJI} 64 KB değil ({} bayt)", flash.len()).into());
    }
    flash[AYAR_FLASH..AYAR_FLASH + AYAR_BOYU].copy_from_slice(&ayar);
    let beklenen = saglama_toplami(&flash);
    let baslik_ayni = flash[BASLIK_FLASH..BASLIK_FLASH + baslik.len()] == baslik[..];
    let mut notlar = format!("beklenen={beklenen:04X}\n");
    if !baslik_ayni {
        flash[BASLIK_FLASH..BASLIK_FLASH + baslik.len()].copy_from_slice(&baslik);
        notlar += &format!("baslik_farkli=1\nbeklenen_baslikla={:04X}\n", saglama_toplami(&flash));
    }
    fs::write(klasor.join("beklenen.txt"), &notlar)?;

    // Tek kullanımlık onay kodu.
    let kod = 1000 + RandomState::new().hash_one(SystemTime::now()) % 9000;
    fs::write(ONAY_DOSYASI, format!("{kod}\n{zaman}\n{}\n", klasor.display()))?;
    gunluge_yaz(&klasor, &format!("hazirla: beklenen {beklenen:04X}, kod üretildi"));

    println!("Yedek alındı: {}", klasor.display());
    println!("  yetenek (0x03) {} bayt, ayar alanı (0x05) {} bayt", baslik.len(), ayar.len());
    println!("Beklenen flash sağlama toplamı: 0x{beklenen:04X}");
    if !baslik_ayni {
        println!("  ! Başlık fabrika imajından farklı. Başlıkla birlikte: 0x{:04X}", saglama_toplami(&flash));
    }
    println!("  (Farklı çıkarsa en olası sebep: REC ya da orijinal programla kaydedilmiş makrolar, 0xB080 sonrası.)");
    println!();
    println!("Hedef: arayüz 0 klavye koleksiyonu\n  {}", yol.to_string_lossy());
    println!("Gönderilecek feature report (64 bayt): {}  (+56 x 00)", hex(&SIHIRLI));
    println!();
    println!("Ne olacak: ROM bootloader devralır, klavye ÇALIŞMAZ. Windows ya yeni bir cihaz (0C45:7040) görür");
    println!("ya da (SonixFlasherC'deki akış) aynı bağlantıyı 0C45:5004 olarak görmeye devam eder.");
    println!("Ekran Klavyesi (osk) ya da yedek klavye açık olsun.");
    println!("Flash'a hiçbir şey yazılmaz. Dönüş: `pusat bootloader cik` ya da klavyeyi çıkar-tak.");
    println!();
    println!("Onay kodu: {kod}  (5 dakika geçerli, tek kullanımlık)");
    println!("Göndermek için:  pusat bootloader gonder --kod {kod}");
    Ok(())
}

/// Onay dosyasını okur, doğrular ve siler (tek kullanımlık). Yedek klasörünü döndürür.
fn onayi_tuket(kod: u32, qmk: bool) -> Sonuc<PathBuf> {
    let icerik = fs::read_to_string(ONAY_DOSYASI)
        .map_err(|_| "onay kodu yok. Önce `pusat bootloader hazirla` çalıştır.")?;
    let mut satirlar = icerik.lines();
    let (Some(k), Some(z), Some(klasor)) = (satirlar.next(), satirlar.next(), satirlar.next()) else {
        let _ = fs::remove_file(ONAY_DOSYASI);
        return Err("onay dosyası bozuk; yeniden `hazirla`".into());
    };
    if k.trim().parse::<u32>().ok() != Some(kod) {
        return Err("onay kodu tutmuyor. Gönderilmedi.".into());
    }
    let yas = simdi().saturating_sub(z.trim().parse().unwrap_or(0));
    fs::remove_file(ONAY_DOSYASI)?;
    if yas > ONAY_SURESI.as_secs() {
        return Err(format!("onay kodunun süresi dolmuş ({yas} sn). Yeniden `pusat bootloader hazirla`.").into());
    }
    let klasor = PathBuf::from(klasor.trim());
    if (satirlar.next().map(str::trim) == Some("qmk")) != qmk {
        return Err("onay kodu başka bir firmware için alınmış (stok / QMK). Yeniden `hazirla`.".into());
    }
    if qmk {
        if !klasor.is_dir() {
            return Err("hazırlık klasörü bulunamadı; yeniden `hazirla`".into());
        }
    } else if !klasor.join("ayar_0000_1000.bin").is_file() {
        return Err("hazırlıktaki yedek bulunamadı; yeniden `hazirla`".into());
    }
    Ok(klasor)
}

// ---------------------------------------------------------------------------------------------------------
// QMK'dan bootloader'a (raw HID, `qmk/keyboards/pusat/k3pro/k3pro.c` → K3_BOOTLOADER). Tuşlardan bağımsız.
// ---------------------------------------------------------------------------------------------------------

/// QMK raw HID: UsagePage 0xFF60, Usage 0x61, 32 baytlık rapor (rapor numarası yok).
const QMK_RAW_SAYFA: u16 = 0xFF60;
const QMK_RAW_KULLANIM: u16 = 0x61;
const QMK_RAPOR: usize = 32;
const K3_IMZA: u8 = 0x4B;
const K3_BOOTLOADER: u8 = 0x57;

pub(crate) fn qmk_var(api: &HidApi) -> bool {
    api.device_list().any(|d| d.vendor_id() == VID && d.product_id() == QMK_PID)
}

fn qmk_raw_yolu(api: &HidApi) -> Sonuc<std::ffi::CString> {
    let adaylar: Vec<_> = api
        .device_list()
        .filter(|d| {
            d.vendor_id() == VID
                && d.product_id() == QMK_PID
                && d.usage_page() == QMK_RAW_SAYFA
                && d.usage() == QMK_RAW_KULLANIM
        })
        .collect();
    match adaylar.as_slice() {
        [d] => Ok(d.path().to_owned()),
        [] => Err("0C45:5104 raw HID arayüzü bulunamadı (keymap `pusat` mı yüklü?)".into()),
        _ => Err("birden çok raw HID arayüzü var; durdum".into()),
    }
}

fn qmk_bootloader_raporu() -> [u8; QMK_RAPOR + 1] {
    let mut r = [0u8; QMK_RAPOR + 1];
    r[1] = K3_BOOTLOADER;
    r[2] = K3_IMZA;
    r[3..11].copy_from_slice(&SIHIRLI);
    r
}

fn qmk_hazirla(api: &HidApi) -> Sonuc {
    let yol = qmk_raw_yolu(api)?;
    let zaman = simdi();
    let klasor = Path::new(OKUMALAR).join(format!("qmkten_{zaman}"));
    fs::create_dir_all(&klasor)?;
    let kod = 1000 + RandomState::new().hash_one(SystemTime::now()) % 9000;
    fs::write(ONAY_DOSYASI, format!("{kod}\n{zaman}\n{}\nqmk\n", klasor.display()))?;
    gunluge_yaz(&klasor, "hazirla (QMK): kod üretildi");
    println!("Klavyede QMK var (0C45:5104). Stok ayar yedeği gerekmiyor.");
    println!("Hedef: raw HID\n  {}", yol.to_string_lossy());
    println!("Gönderilecek (32 bayt): {}  (+21 x 00)", hex(&qmk_bootloader_raporu()[1..11]));
    println!();
    println!("Ne olacak: QMK sıfırlanıp ROM bootloader'a geçer, 0C45:7040 olarak görünür. Klavye ÇALIŞMAZ.");
    println!("Flash'a hiçbir şey yazılmaz. Dönüş: `pusat bootloader cik` (QMK geri gelir).");
    println!();
    println!("Onay kodu: {kod}  (5 dakika geçerli, tek kullanımlık)");
    println!("Göndermek için:  pusat bootloader gonder --kod {kod}");
    Ok(())
}

/// QMK'ya bootloader komutunu gönderir. `Ok(true)`: QMK kabul etti; `Ok(false)`: cevap gelmedi (hemen
/// sıfırlanmış olabilir). Reddederse hata (hiçbir şey olmamıştır).
pub(crate) fn qmk_bootloader_iste(api: &HidApi, ham: bool) -> Sonuc<bool> {
    let cihaz = api.open_path(&qmk_raw_yolu(api)?)?;
    let rapor = qmk_bootloader_raporu();
    if ham {
        eprintln!("→ raw {}", hex(&rapor[1..11]));
    }
    cihaz.write(&rapor)?;
    let mut cevap = [0u8; QMK_RAPOR];
    match cihaz.read_timeout(&mut cevap, 500) {
        Ok(n) if n >= 2 && cevap[0] == K3_BOOTLOADER && cevap[1] == 0 => Ok(true),
        Ok(n) if n >= 2 && cevap[0] == K3_BOOTLOADER => Err("QMK komutu reddetti (dizi tutmadı). Hiçbir şey olmadı.".into()),
        _ => Ok(false),
    }
}

fn qmk_gonder(api: &mut HidApi, kod: u32, ham: bool) -> Sonuc {
    qmk_raw_yolu(api)?;
    let klasor = onayi_tuket(kod, true)?;
    gunluge_yaz(&klasor, "gonder (QMK): bootloader komutu gönderiliyor");
    if qmk_bootloader_iste(api, ham)? {
        println!("QMK kabul etti. Bootloader bekleniyor…");
    } else {
        println!("Cevap gelmedi (QMK hemen sıfırlanmış olabilir). Bootloader bekleniyor…");
    }
    let son = Instant::now() + GECIS_SURESI;
    while Instant::now() < son {
        sleep(Duration::from_millis(250));
        api.refresh_devices()?;
        if bootloader_var(api) {
            gunluge_yaz(&klasor, "gonder (QMK): 0C45:7040 göründü");
            println!("Bootloader göründü: 0C45:7040.");
            println!("Sıradaki: `pusat bootloader bilgi` (sadece okur).");
            return Ok(());
        }
    }
    gunluge_yaz(&klasor, "gonder (QMK): 7040 görünmedi");
    Err(format!("{} sn içinde 0C45:7040 görünmedi. Klavye hâlâ QMK'daysa hiçbir şey olmamıştır.", GECIS_SURESI.as_secs()).into())
}

/// Adım 2: sihirli diziyi arayüz 0'a gönderir ve bootloader'ın görünmesini bekler.
pub fn gonder(api: &mut HidApi, kod: u32, ham: bool) -> Sonuc {
    if bootloader_var(api) {
        return Err("klavye zaten bootloader'da (0C45:7040). Gönderilmedi.".into());
    }
    if orijinal_program_acik() {
        return Err(format!("orijinal program ({ORIJINAL_PROGRAM}) açık. Önce onu kapat.").into());
    }
    if qmk_var(api) {
        return qmk_gonder(api, kod, ham);
    }
    let yol = arayuz0_yolu(api)?;
    let klasor = onayi_tuket(kod, false)?;

    let cihaz = api.open_path(&yol)?;
    let rapor = sihirli_rapor();
    if ham {
        eprintln!("→ feature {}", hex(&rapor[..9]));
    }
    gunluge_yaz(&klasor, "gonder: sihirli dizi gönderiliyor");
    match cihaz.send_feature_report(&rapor) {
        Ok(()) => println!("Gönderildi. Bootloader bekleniyor…"),
        // Firmware veri aşamasında atladığı için USB onayı gelmeyebilir; bu hata beklenebilir.
        Err(e) => println!("Gönderim hata döndürdü ({e}). Klavye onay vermeden atlamış olabilir; bekleniyor…"),
    }
    drop(cihaz);

    let son = Instant::now() + DEVRALMA_BEKLEME;
    let mut koptu = false;
    while Instant::now() < son {
        sleep(Duration::from_millis(250));
        api.refresh_devices()?;
        if !koptu && !stok_var(api) {
            koptu = true;
            println!("  klavye USB'den koptu");
        }
        if bootloader_var(api) {
            gunluge_yaz(&klasor, "gonder: 0C45:7040 göründü");
            println!("Bootloader göründü: 0C45:7040.");
            println!("Sıradaki: `pusat bootloader bilgi` (sadece okur), sonra `pusat bootloader cik`.");
            return Ok(());
        }
    }
    if koptu {
        gunluge_yaz(&klasor, "gonder: koptu, 7040 görünmedi");
        return Err(format!(
            "klavye koptu ama {} sn içinde 0C45:7040 görünmedi. Biraz bekleyip `pusat bootloader bilgi` dene; \
             olmazsa klavyeyi çıkar-tak: stok firmware açılır.",
            DEVRALMA_BEKLEME.as_secs()
        )
        .into());
    }
    gunluge_yaz(&klasor, "gonder: 7040 görünmedi, bağlantı aynı (devralma bekleniyor)");
    println!("Windows yeni cihaz görmedi; bağlantı 0C45:5004 olarak duruyor.");
    println!("Beklenen durum bu olabilir: ROM bootloader bağlantıyı devralır (SonixFlasherC de böyle çalışıyor).");
    println!("Klavye şu an çalışmıyorsa bootloader'dadır.");
    println!("Sıradaki: `pusat bootloader bilgi` (sadece okur). Cevap bootloader'ın imzasını taşımazsa");
    println!("klavye stok firmware'dedir; o zaman hiçbir şey olmamış demektir.");
    Ok(())
}

/// Bootloader'a giden yol: ayrı cihaz (`7040`) varsa o, yoksa var olan bağlantının arayüz 0 klavye
/// koleksiyonu (bootloader bağlantıyı devraldığında Windows hâlâ `5004` görüyor). İkinci durumda cevaplar
/// [`boot_sorgu`] tarafından bootloader imzasına (`0x0055AA0n`, `FAFAFAFA`) göre doğrulanır; klavye aslında
/// stok firmware'deyse imza tutmaz ve hiçbir şey yapılmaz.
fn bootloader_ac(api: &HidApi) -> Sonuc<(HidDevice, bool)> {
    let (c, ayri) = bootloader_bul(api)?;
    if !ayri {
        println!("(0C45:7040 yok; devralınmış bağlantı üzerinden soruluyor: 0C45:5004 arayüz 0)");
    }
    Ok((c, ayri))
}

/// [`bootloader_ac`]'ın ekrana bir şey yazmayan hali. İkinci değer: bootloader ayrı cihaz (`7040`) mı.
pub(crate) fn bootloader_bul(api: &HidApi) -> Sonuc<(HidDevice, bool)> {
    if let Some(d) = api.device_list().find(|d| d.vendor_id() == VID && d.product_id() == BOOT_PID) {
        return Ok((d.open_device(api)?, true));
    }
    let yol = arayuz0_yolu(api).map_err(|e| format!("0C45:7040 yok, devralınmış bağlantı da bulunamadı: {e}"))?;
    Ok((api.open_path(&yol)?, false))
}

/// Bir bootloader komutu gönderir ve (dönüş komutu dışında) cevabını okuyup doğrular.
pub(crate) fn boot_sorgu(c: &HidDevice, k: BootKomutu, ham: bool) -> Sonuc<[u8; RAPOR]> {
    let istek = boot_istegi(k);
    if ham {
        eprintln!("→ {}", hex(&istek[1..4]));
    }
    c.send_feature_report(&istek)?;
    boot_cevap(c, k, 5, ham)
}

/// Bootloader'ın cevabını okur ve imzasını (`0x0055AA00 | komut`, `FAFAFAFA`) doğrular.
fn boot_cevap(c: &HidDevice, k: BootKomutu, deneme: u32, ham: bool) -> Sonuc<[u8; RAPOR]> {
    let mut tampon = [0u8; RAPOR + 1];
    let mut son_hata = None;
    for _ in 0..deneme {
        tampon.fill(0);
        match c.get_feature_report(&mut tampon) {
            Ok(n) if n >= 9 => {
                let mut cevap = [0u8; RAPOR];
                cevap.copy_from_slice(&tampon[1..]);
                if ham {
                    eprintln!("← {}", hex(&cevap[..16]));
                }
                let komut = u32::from_le_bytes(cevap[0..4].try_into()?);
                let durum = u32::from_le_bytes(cevap[4..8].try_into()?);
                if komut != 0x0055_AA00 | k as u32 {
                    return Err(format!("beklenmeyen cevap: {}", hex(&cevap[..8])).into());
                }
                if durum != 0xFAFA_FAFA {
                    return Err(format!("bootloader komutu kabul etmedi (durum {durum:08x})").into());
                }
                return Ok(cevap);
            }
            Ok(n) => son_hata = Some(format!("kısa cevap ({n} bayt)")),
            Err(e) => son_hata = Some(e.to_string()),
        }
        sleep(Duration::from_millis(100));
    }
    Err(format!("bootloader cevap vermedi: {}", son_hata.unwrap_or_default()).into())
}

fn cs_seviyesi(v: u16) -> &'static str {
    match v {
        0x0000 | 0xFFFF => "CS0 (kilit yok)",
        0x5A5A => "CS1",
        0xA5A5 => "CS2",
        0x55AA => "CS3",
        _ => "bilinmiyor",
    }
}

/// Adım 3: bootloader'dan sürüm, çip, kod güvenliği ve sağlama toplamı okur. Hiçbir şey yazmaz.
pub fn bilgi(api: &HidApi, ham: bool) -> Sonuc {
    let (c, ayri) = bootloader_ac(api)?;
    let s = boot_sorgu(&c, BootKomutu::Surum, ham).map_err(|e| -> Box<dyn Error> {
        if ayri {
            e
        } else {
            format!("{e}\nBootloader imzası yok: klavye büyük ihtimalle stok firmware'de, hiçbir şey olmamış.").into()
        }
    })?;
    let (aile, cip, revizyon) = (s[8], s[9], s[11]);
    let cs = u16::from_le_bytes([s[14], s[15]]);
    let t = boot_sorgu(&c, BootKomutu::SaglamaToplami, ham)?;
    let toplam = u16::from_le_bytes([t[8], t[9]]);

    let cip_adi = match (aile, cip) {
        (32, 3) => "SN32F24xB",
        _ => "beklenmeyen",
    };
    let mut rapor = String::new();
    rapor += &format!("surum_cevabi={}\n", hex(&s[..16]));
    rapor += &format!("cip={aile}.{cip}.{revizyon} ({cip_adi})\n");
    rapor += &format!("cs={cs:04X} ({})\n", cs_seviyesi(cs));
    rapor += &format!("saglama_toplami={toplam:04X}\n");

    println!("Çip:              {aile}.{cip}.{revizyon} → {cip_adi}");
    println!("Kod güvenliği:    0x{cs:04X} → {}", cs_seviyesi(cs));
    println!("Sağlama toplamı:  0x{toplam:04X}");

    // QMK'dan gelindiyse (son hazırlık qmkten_): flash = QMK imajı + QMK'nın kendi ayarları, bilinen bir
    // toplam yok. Okuma o klasöre yazılır; stok ön testinin klasörü (son_bilgi_toplami) karışmaz.
    let qmkten = en_son_qmkten();
    if let Some(q) = qmkten.as_ref().filter(|q| en_son_ontest().is_none_or(|o| klasor_zamani(q) > klasor_zamani(&o))) {
        println!("  (QMK'dan gelindi: toplam, QMK imajına ve QMK'nın flash'a kaydettiği ayarlara bağlı)");
        let _ = fs::write(q.join(format!("bootloader_bilgi_{}.txt", simdi())), &rapor);
        gunluge_yaz(q, &format!("bilgi: cs {cs:04X}, toplam {toplam:04X}"));
        println!("Sıradaki: `pusat bootloader yukle --dosya ...` ya da `pusat bootloader cik` (QMK'ya döner).");
        return Ok(());
    }
    if let Some(klasor) = en_son_ontest() {
        let beklenen = fs::read_to_string(klasor.join("beklenen.txt")).unwrap_or_default();
        let degerler: Vec<u16> = beklenen
            .lines()
            .filter_map(|l| l.split_once('='))
            .filter(|(a, _)| a.starts_with("beklenen"))
            .filter_map(|(_, v)| u16::from_str_radix(v.trim(), 16).ok())
            .collect();
        match degerler.first() {
            Some(_) if degerler.contains(&toplam) => {
                println!("  ✓ hazırlıkta hesaplanan değerle aynı: flash'ın 64 KB'ı bayt bayt biliniyor");
            }
            Some(&b) => println!("  ✗ beklenen 0x{b:04X}. Flash modelimizde eksik var; QMK'dan önce anlaşılmalı."),
            None => println!("  (beklenen değer bulunamadı: {})", klasor.display()),
        }
        let _ = fs::write(klasor.join(format!("bootloader_bilgi_{}.txt", simdi())), &rapor);
        gunluge_yaz(&klasor, &format!("bilgi: cs {cs:04X}, toplam {toplam:04X}"));
    }
    println!("Sıradaki: `pusat bootloader cik` (stoka dön). Olmazsa klavyeyi çıkar-tak.");
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------
// Yükleme (flash'a yazar)
// ---------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum ImajTuru {
    /// Fabrika imajı + en son ön test yedeğinin ayar alanı: ön testte doğrulanan stok flash'ın aynısı.
    Stok { yedek: PathBuf },
    Qmk { dosya: PathBuf },
}

#[derive(Debug)]
struct Imaj {
    tur: ImajTuru,
    veri: Vec<u8>,
    toplam: u16,
    ozet: u64,
}

impl Imaj {
    fn yeni(tur: ImajTuru, veri: Vec<u8>) -> Self {
        Imaj { toplam: saglama_toplami(&veri), ozet: ozet(&veri), tur, veri }
    }

    fn etiket(&self) -> String {
        match &self.tur {
            ImajTuru::Stok { yedek } => format!("stok (fabrika kodu + {} ayarları)", yedek.display()),
            ImajTuru::Qmk { dosya } => format!("QMK ({})", dosya.display()),
        }
    }

    fn stok_mu(&self) -> bool {
        matches!(self.tur, ImajTuru::Stok { .. })
    }
}

/// FNV-1a 64. Onay kodunu imajın içeriğine bağlar: kod verildikten sonra dosya değişirse yazılmaz.
fn ozet(veri: &[u8]) -> u64 {
    veri.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn sozcuk(veri: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([veri[i], veri[i + 1], veri[i + 2], veri[i + 3]])
}

/// Tam boy, açılabilir bir Cortex-M0 imajı mı: yığın RAM'de, sıfırlama vektörü Thumb ve vektör tablosundan
/// sonra, imajın içinde.
pub(crate) fn vektor_denetle(veri: &[u8]) -> Sonuc {
    if veri.len() != FLASH_BOYU {
        return Err(format!("imaj {} bayt; tam {FLASH_BOYU} bayt olmalı", veri.len()).into());
    }
    let (yigin, sifirlama) = (sozcuk(veri, 0), sozcuk(veri, 4));
    if !RAM.contains(&yigin) || yigin % 4 != 0 {
        return Err(format!("yığın değeri 0x{yigin:08X} RAM'de değil: imaj bozuk ya da bu çip için değil").into());
    }
    // Cortex-M0 vektör tablosu: 16 çekirdek + 32 kesme = 0xC0 bayt.
    if sifirlama & 1 == 0 || !(0xC0..FLASH_BOYU as u32).contains(&(sifirlama & !1)) {
        return Err(format!("sıfırlama vektörü 0x{sifirlama:08X} geçersiz").into());
    }
    Ok(())
}

/// İmajda verilen kimlikle bir USB cihaz tanımlayıcısı (`12 01 …`, VID / PID bayt 8-11) var mı.
pub(crate) fn usb_tanimlayicisi_var(veri: &[u8], vid: u16, pid: u16) -> bool {
    let [v0, v1] = vid.to_le_bytes();
    let [p0, p1] = pid.to_le_bytes();
    veri.windows(12).any(|w| w[..2] == [0x12, 0x01] && w[8..12] == [v0, v1, p0, p1])
}

fn stok_imaji() -> Sonuc<Imaj> {
    let mut veri = fs::read(FABRIKA_IMAJI).map_err(|e| format!("{FABRIKA_IMAJI}: {e}"))?;
    if veri.len() != FLASH_BOYU || saglama_toplami(&veri) != FABRIKA_TOPLAMI {
        return Err(format!("{FABRIKA_IMAJI} beklenen fabrika imajı değil (boy ya da toplam tutmuyor)").into());
    }
    let yedek = en_son_ontest().ok_or("ön test yedeği yok; önce `pusat bootloader hazirla`")?;
    let ayar = fs::read(yedek.join("ayar_0000_1000.bin"))?;
    let baslik = fs::read(yedek.join("yetenek_0000_002c.bin"))?;
    if ayar.len() != AYAR_BOYU {
        return Err(format!("{}: ayar yedeği {} bayt, {AYAR_BOYU} olmalı", yedek.display(), ayar.len()).into());
    }
    // Başlık fabrika imajındakiyle aynı olmalı. Farklıysa flash'taki gerçek hali belirsiz; tahminle yazılmaz.
    if veri[BASLIK_FLASH..BASLIK_FLASH + baslik.len()] != baslik[..] {
        return Err("yedekteki başlık (0x03) fabrika imajından farklı; hangisinin flash'ta olduğu belirsiz. Durdum.".into());
    }
    veri[AYAR_FLASH..AYAR_FLASH + AYAR_BOYU].copy_from_slice(&ayar);
    vektor_denetle(&veri)?;
    if !usb_tanimlayicisi_var(&veri, VID, PID) {
        return Err("stok imajında 0C45:5004 tanımlayıcısı bulunamadı; durdum".into());
    }
    Ok(Imaj::yeni(ImajTuru::Stok { yedek }, veri))
}

fn qmk_imaji(dosya: &Path) -> Sonuc<Imaj> {
    let klasor = fs::canonicalize(QMK_KLASORU).map_err(|e| format!("{QMK_KLASORU}: {e}"))?;
    let tam = fs::canonicalize(dosya).map_err(|e| format!("{}: {e}", dosya.display()))?;
    if !tam.starts_with(&klasor) || tam.extension().is_none_or(|u| u != "bin") {
        return Err(format!("sadece {QMK_KLASORU}/ içindeki .bin dosyaları yazılır (wsl_derle.sh çıktısı)").into());
    }
    let veri = fs::read(&tam)?;
    vektor_denetle(&veri)?;
    if !usb_tanimlayicisi_var(&veri, VID, QMK_PID) {
        return Err(format!("imajda 0C45:{QMK_PID:04X} tanımlayıcısı yok: bizim QMK tanımımızdan derlenmemiş").into());
    }
    Ok(Imaj::yeni(ImajTuru::Qmk { dosya: dosya.to_path_buf() }, veri))
}

/// En son `bilgi`'de bootloader'dan okunan 64 KB toplamı.
fn son_bilgi_toplami() -> Option<u16> {
    let klasor = en_son_ontest()?;
    let mut dosyalar: Vec<PathBuf> = fs::read_dir(&klasor)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("bootloader_bilgi_")))
        .collect();
    dosyalar.sort();
    let icerik = fs::read_to_string(dosyalar.pop()?).ok()?;
    let deger = icerik.lines().find_map(|l| l.strip_prefix("saglama_toplami="))?;
    u16::from_str_radix(deger.trim(), 16).ok()
}

fn yukleme_onayini_tuket(kod: u32) -> Sonuc<(u64, bool)> {
    let icerik = fs::read_to_string(YUKLEME_ONAYI).map_err(|_| "yükleme onay kodu yok. Önce kodsuz `yukle` çalıştır.")?;
    let s: Vec<&str> = icerik.lines().map(str::trim).collect();
    let [k, zaman, ozet_hex, donus, ..] = s.as_slice() else {
        let _ = fs::remove_file(YUKLEME_ONAYI);
        return Err("onay dosyası bozuk; yeniden kodsuz `yukle`".into());
    };
    if k.parse::<u32>().ok() != Some(kod) {
        return Err("onay kodu tutmuyor. Hiçbir şey gönderilmedi.".into());
    }
    fs::remove_file(YUKLEME_ONAYI)?;
    let yas = simdi().saturating_sub(zaman.parse().unwrap_or(0));
    if yas > YUKLEME_ONAY_SURESI.as_secs() {
        return Err(format!("onay kodunun süresi dolmuş ({yas} sn). Yeniden kodsuz `yukle`.").into());
    }
    Ok((u64::from_str_radix(ozet_hex, 16)?, *donus == "1"))
}

/// Kodsuz `yukle`: imajı kurar, denetler, özetini gösterir, onay kodu verir. Klavyeye hiçbir şey göndermez.
/// Kodlu `yukle`: onayı tüketir, imajın değişmediğini doğrular, yazar.
pub fn yukle(api: &HidApi, stok: bool, dosya: Option<&Path>, donus: bool, kod: Option<u32>, ham: bool) -> Sonuc {
    let imaj = match (stok, dosya) {
        (true, None) => stok_imaji()?,
        (false, Some(d)) => qmk_imaji(d)?,
        _ => return Err("ya `--stok` ya da `--dosya <qmk.bin>` ver".into()),
    };
    if donus && !stok {
        return Err("`--donus` sadece `--stok` ile kullanılır".into());
    }
    let Some(kod) = kod else {
        return yukleme_hazirla(&imaj, donus);
    };
    let (onayli_ozet, onayli_donus) = yukleme_onayini_tuket(kod)?;
    if onayli_ozet != imaj.ozet || onayli_donus != donus {
        return Err("imaj ya da seçenekler onaydan sonra değişti. Hiçbir şey gönderilmedi; yeniden kodsuz `yukle`.".into());
    }
    yaz(api, &imaj, donus, ham)
}

fn yukleme_hazirla(imaj: &Imaj, donus: bool) -> Sonuc {
    let parca = imaj.veri.len() / RAPOR;
    println!("İmaj: {}", imaj.etiket());
    println!("  {} bayt ({parca} parça × {RAPOR}), toplam 0x{:04X}", imaj.veri.len(), imaj.toplam);
    println!("  yığın 0x{:08X}, sıfırlama 0x{:08X}", sozcuk(&imaj.veri, 0), sozcuk(&imaj.veri, 4));
    match &imaj.tur {
        ImajTuru::Stok { .. } => match (son_bilgi_toplami(), donus) {
            (Some(t), false) if t == imaj.toplam => {
                println!("  ✓ son `bilgi` toplamıyla aynı (0x{t:04X}): klavyedeki flash'ın bayt bayt aynısı.");
                println!("    Prova: içerik değişmeyecek, sadece yazma yolu sınanacak.");
            }
            (Some(t), false) => {
                return Err(format!(
                    "son `bilgi` toplamı 0x{t:04X}, imaj 0x{:04X}. Prova için aynı olmalı; yedek eski olabilir. \
                     Yeniden `hazirla` + `bilgi`. (QMK'dan stoka dönüş için `--donus`.)",
                    imaj.toplam
                )
                .into());
            }
            (None, false) => return Err("son `bilgi` toplamı yok; prova için önce bootloader'da `bilgi`".into()),
            (_, true) => println!("  Stoka dönüş: klavyedeki içerik (QMK) bununla değiştirilecek."),
        },
        ImajTuru::Qmk { .. } => println!("  ✓ USB kimliği 0C45:{QMK_PID:04X} imajda var."),
    }
    println!();
    println!("Kurallar:");
    println!("  - Bu adım klavyeye hiçbir şey göndermedi. Yazmadan önce klavye bootloader'da olmalı (hazirla → gonder).");
    println!("  - Yazma birkaç saniye sürer. Bu sırada kabloya dokunma, bilgisayarı uyutma.");
    println!("  - Hata çıkarsa klavyeyi ÇIKARMA: bootloader çalışmaya devam eder. Çıkarırsan klavye eksik flash'la");
    println!("    açılır ve kurtarmak için kasayı açmak (BOOT pini) gerekir.");
    let kod = 1000 + RandomState::new().hash_one(SystemTime::now()) % 9000;
    fs::write(YUKLEME_ONAYI, format!("{kod}\n{}\n{:016x}\n{}\n", simdi(), imaj.ozet, u8::from(donus)))?;
    let secenek = match &imaj.tur {
        ImajTuru::Stok { .. } if donus => "--stok --donus".to_string(),
        ImajTuru::Stok { .. } => "--stok".to_string(),
        ImajTuru::Qmk { dosya } => format!("--dosya {}", dosya.display()),
    };
    println!();
    println!("Onay kodu: {kod}  ({} dk geçerli, tek kullanımlık, bu imaja bağlı)", YUKLEME_ONAY_SURESI.as_secs() / 60);
    println!("Yazmak için:  pusat bootloader yukle {secenek} --kod {kod}");
    Ok(())
}

fn yarida(parca: usize, toplam: usize, neden: &str) -> Box<dyn Error> {
    format!(
        "YAZMA DOĞRULANAMADI ({parca} / {toplam} parça): {neden}\n\
         Klavyeyi ÇIKARMA, bilgisayarı kapatma: bootloader hâlâ çalışıyor, flash eksik olabilir.\n\
         Çıkarırsan klavye eksik flash'la açılır ve kurtarmak için kasayı açmak (BOOT pini) gerekir.\n\
         Kodsuz `yukle` ile yeni onay kodu alıp yazmayı tekrar dene. `cik` bu durumda reddeder."
    )
    .into()
}

/// Yazmadan önceki denetim: bootloader'la konuşuluyor (imza), çip SN32F24xB, kod güvenliği CS0. Klavyedeki
/// 64 KB'ın toplamını döndürür. Sadece okur.
pub(crate) fn cip_denetle(c: &HidDevice, ham: bool) -> Sonuc<u16> {
    let s = boot_sorgu(c, BootKomutu::Surum, ham)
        .map_err(|e| format!("{e}\nKlavye bootloader'da değil ya da cevap vermiyor. Hiçbir şey yazılmadı."))?;
    if (s[8], s[9]) != (32, 3) {
        return Err(format!("çip {}.{} beklenen SN32F24xB değil. Yazılmadı.", s[8], s[9]).into());
    }
    let cs = u16::from_le_bytes([s[14], s[15]]);
    if cs != 0x0000 && cs != 0xFFFF {
        return Err(format!("kod güvenliği CS0 değil (0x{cs:04X}). Bu araç CS değiştirmez. Yazılmadı.").into());
    }
    let t = boot_sorgu(c, BootKomutu::SaglamaToplami, ham)?;
    Ok(u16::from_le_bytes([t[8], t[9]]))
}

/// Yarıda kalan yazma: kaç parça gönderilmişti, neden.
#[derive(Debug)]
pub(crate) struct Yarida {
    pub parca: usize,
    pub toplam: usize,
    pub neden: String,
}

/// 64 KB'ın tamamını yazar ve bootloader'ın iki toplamıyla (son cevap, 64 KB) doğrular. Klavyenin bootloader'da
/// olduğu ve [`cip_denetle`]'den geçtiği varsayılır. Başarıda 64 KB toplamını döndürür. `ilerleme(gönderilen,
/// toplam)` her parçadan sonra çağrılır; ekrana yazmak çağıranın işi.
pub(crate) fn flash_yaz(c: &HidDevice, veri: &[u8], ham: bool, mut ilerleme: impl FnMut(usize, usize)) -> Result<u16, Yarida> {
    let parca = veri.len() / RAPOR;
    let yarim = |i: usize, neden: String| Yarida { parca: i, toplam: parca, neden };
    if veri.len() != FLASH_BOYU {
        return Err(yarim(0, format!("imaj {} bayt, {FLASH_BOYU} olmalı; hiçbir şey gönderilmedi", veri.len())));
    }
    let toplam = saglama_toplami(veri);

    // Programlama komutu: ofset 0, parça sayısı.
    let mut r = boot_istegi(BootKomutu::Programla);
    r[5..9].copy_from_slice(&0u32.to_le_bytes());
    r[9..13].copy_from_slice(&(parca as u32).to_le_bytes());
    if ham {
        eprintln!("→ {}", hex(&r[1..13]));
    }
    c.send_feature_report(&r).map_err(|e| yarim(0, e.to_string()))?;
    boot_cevap(c, BootKomutu::Programla, 5, ham).map_err(|e| yarim(0, e.to_string()))?;

    for (i, p) in veri.chunks(RAPOR).enumerate() {
        let mut r = [0u8; RAPOR + 1];
        r[1..].copy_from_slice(p);
        c.send_feature_report(&r).map_err(|e| yarim(i, e.to_string()))?;
        ilerleme(i + 1, parca);
    }

    // Son cevap: bayt 8-9 bootloader'ın yazdıklarının toplamı, bayt 60-63 son parçanın son 4 baytı.
    let son = boot_cevap(c, BootKomutu::Programla, 50, ham).map_err(|e| yarim(parca, e.to_string()))?;
    let alinan_toplam = u16::from_le_bytes([son[8], son[9]]);
    let (alinan_son, beklenen_son) = (sozcuk(&son, 60), sozcuk(veri, FLASH_BOYU - 4));
    if alinan_toplam != toplam || alinan_son != beklenen_son {
        return Err(yarim(
            parca,
            format!(
                "bootloader'ın cevabı tutmuyor: toplam 0x{alinan_toplam:04X} (beklenen 0x{toplam:04X}), \
                 son sözcük 0x{alinan_son:08X} (beklenen 0x{beklenen_son:08X})"
            ),
        ));
    }
    let t = boot_sorgu(c, BootKomutu::SaglamaToplami, ham).map_err(|e| yarim(parca, e.to_string()))?;
    let sonra = u16::from_le_bytes([t[8], t[9]]);
    if sonra != toplam {
        return Err(yarim(parca, format!("64 KB toplamı 0x{sonra:04X}, beklenen 0x{toplam:04X}")));
    }
    Ok(sonra)
}

/// Kullanıcı moduna dönüş komutunu gönderir. Bootloader hemen yeniden başladığı için gönderim hata dönebilir;
/// o durumda hatanın metni döner (beklenebilir, dönüş yine olmuş olabilir).
pub(crate) fn kullanici_moduna_gonder(c: &HidDevice, ham: bool) -> Option<String> {
    let istek = boot_istegi(BootKomutu::KullaniciModu);
    if ham {
        eprintln!("→ {}", hex(&istek[1..4]));
    }
    c.send_feature_report(&istek).err().map(|e| e.to_string())
}

fn yaz(api: &HidApi, imaj: &Imaj, donus: bool, ham: bool) -> Sonuc {
    use std::io::Write;

    let (c, _) = bootloader_ac(api)?;
    let onceki = cip_denetle(&c, ham)?;
    println!("Bootloader: SN32F24xB, CS0. Klavyedeki toplam 0x{onceki:04X}, imaj 0x{:04X}.", imaj.toplam);
    if imaj.stok_mu() && !donus && onceki != imaj.toplam {
        return Err("prova için klavyedeki içerik imajla aynı olmalıydı. Yedek eski olabilir. Yazılmadı.".into());
    }

    let klasor = en_son_ontest();
    let gunluk = |s: &str| {
        if let Some(k) = &klasor {
            gunluge_yaz(k, s);
        }
    };
    fs::write(YAZMA_IZI, format!("{}\n{}\n0x{:04X}\n", simdi(), imaj.etiket(), imaj.toplam))?;
    gunluk(&format!("yukle: başlıyor, {}, toplam {:04X}, önceki {onceki:04X}", imaj.etiket(), imaj.toplam));

    // Bundan sonraki her hata "yarıda" sayılır.
    let baslangic = Instant::now();
    let mut onda = 0;
    let sonuc = flash_yaz(&c, &imaj.veri, ham, |gonderilen, parca| {
        let simdiki = gonderilen * 10 / parca;
        if simdiki > onda {
            onda = simdiki;
            print!("{}% ", onda * 10);
            let _ = std::io::stdout().flush();
        }
    });
    println!();
    let sonra = sonuc.map_err(|y| {
        gunluk(&format!("yukle: yarıda ({} / {}): {}", y.parca, y.toplam, y.neden));
        yarida(y.parca, y.toplam, &y.neden)
    })?;
    fs::remove_file(YAZMA_IZI)?;
    gunluk(&format!("yukle: doğrulandı, toplam {sonra:04X}"));
    println!(
        "✓ Yazıldı ve doğrulandı ({:.1} sn). Bootloader'ın 64 KB toplamı 0x{sonra:04X}, imajla aynı.",
        baslangic.elapsed().as_secs_f32()
    );
    println!("Sıradaki: `pusat bootloader cik`.");
    Ok(())
}

/// Adım 4: kullanıcı moduna dön (stok firmware ya da yeni yazılan QMK) ve geri gelmesini bekle.
/// Son yazma doğrulanmadıysa reddeder: eksik flash'la açılan klavyeye yazılımla geri girilemez.
pub fn cik(api: &mut HidApi, yine_de: bool, ham: bool) -> Sonuc {
    if Path::new(YAZMA_IZI).exists() && !yine_de {
        return Err(format!(
            "son yazma doğrulanmadı ({YAZMA_IZI}). Şimdi çıkılırsa klavye eksik flash'la açılabilir ve kurtarmak\n\
             için kasayı açmak gerekir. Önce yazmayı tamamla. Durum kesin biliniyorsa: `cik --yine-de`."
        )
        .into());
    }
    let ayri = {
        let (c, ayri) = bootloader_ac(api)?;
        if !ayri {
            // Devralınmış bağlantıda önce gerçekten bootloader'la konuştuğumuzu doğrula.
            boot_sorgu(&c, BootKomutu::Surum, ham)
                .map_err(|e| format!("{e}\nBootloader imzası yok; dönüş komutu gönderilmedi. Klavye çalışmıyorsa çıkar-tak."))?;
        }
        // Bootloader hemen yeniden başladığı için hata dönebilir.
        if let Some(e) = kullanici_moduna_gonder(&c, ham) {
            println!("Gönderim hata döndürdü ({e}); bekleniyor…");
        }
        ayri
    };
    if !ayri {
        // Bağlantı Windows'un gözünde hiç kopmadı; firmware USB'yi baştan kurunca Windows fark etmeyebilir.
        sleep(Duration::from_secs(3));
        if let Some(k) = en_son_ontest() {
            gunluge_yaz(&k, "cik: dönüş komutu devralınmış bağlantıdan gönderildi");
        }
        println!("Dönüş komutu gönderildi. Klavyede bir tuşa bas (ör. Caps Lock ışığı yanıyor mu?).");
        println!("Çalışmıyorsa klavyeyi çıkar-tak: flash doğrulanmış durumda, firmware açılır.");
        println!("Sonra kontrol: `pusat liste` (stok 0C45:5004, QMK 0C45:5104).");
        return Ok(());
    }
    let son = Instant::now() + GECIS_SURESI;
    while Instant::now() < son {
        sleep(Duration::from_millis(250));
        api.refresh_devices()?;
        if bootloader_var(api) {
            continue;
        }
        let gelen = api
            .device_list()
            .find(|d| d.vendor_id() == VID && (d.product_id() == PID || d.product_id() == QMK_PID))
            .map(|d| d.product_id());
        if let Some(pid) = gelen {
            let ad = if pid == PID { "stok firmware" } else { "QMK" };
            if let Some(k) = en_son_ontest() {
                gunluge_yaz(&k, &format!("cik: 0C45:{pid:04X} ({ad}) geldi"));
            }
            println!("{ad} açıldı (0C45:{pid:04X}).");
            return Ok(());
        }
    }
    Err(format!("{} sn içinde klavye geri gelmedi. Çıkar-tak (flash doğrulanmışsa güvenli).", GECIS_SURESI.as_secs()).into())
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn sihirli_dizi() {
        let r = sihirli_rapor();
        assert_eq!(r.len(), 65);
        assert_eq!(r[0], 0, "rapor numarası yok");
        assert_eq!(u32::from_le_bytes(r[1..5].try_into().unwrap()), 0x5AA5_55AA);
        assert_eq!(u32::from_le_bytes(r[5..9].try_into().unwrap()), 0xCC33_00FF);
        assert!(r[9..].iter().all(|&b| b == 0));
    }

    #[test]
    fn bootloader_istekleri() {
        assert_eq!(boot_istegi(BootKomutu::Surum)[..4], [0, 0x01, 0xAA, 0x55]);
        assert_eq!(boot_istegi(BootKomutu::SaglamaToplami)[..4], [0, 0x06, 0xAA, 0x55]);
        assert_eq!(boot_istegi(BootKomutu::KullaniciModu)[..4], [0, 0x07, 0xAA, 0x55]);
        assert!(boot_istegi(BootKomutu::Surum)[4..].iter().all(|&b| b == 0));
    }

    #[test]
    fn toplam() {
        assert_eq!(saglama_toplami(&[0x01, 0x00, 0xFF, 0xFF]), 0x0000);
        assert_eq!(saglama_toplami(&[0x34, 0x12, 0x01, 0x00]), 0x1235);
    }

    #[test]
    fn fabrika_imaji_toplami() {
        // Sadece imaj yerindeyse (re/ git'e eklenmiyor).
        let yol = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(FABRIKA_IMAJI);
        if let Ok(imaj) = fs::read(yol) {
            assert_eq!(saglama_toplami(&imaj), 0x74CC, "Upgrade Package'daki değer");
        }
    }

    #[test]
    fn qmk_bootloader_istegi() {
        let r = qmk_bootloader_raporu();
        assert_eq!(r.len(), 33);
        assert_eq!(r[..11], [0, 0x57, 0x4B, 0xAA, 0x55, 0xA5, 0x5A, 0xFF, 0x00, 0x33, 0xCC]);
        assert!(r[11..].iter().all(|&b| b == 0));
    }

    #[test]
    fn programlama_istegi() {
        let mut r = boot_istegi(BootKomutu::Programla);
        r[5..9].copy_from_slice(&0u32.to_le_bytes());
        r[9..13].copy_from_slice(&1024u32.to_le_bytes());
        // SonixFlasherC: buf[0]=0x05, buf[1..3]=0x55AA (LE), buf[4..8]=ofset, buf[8..12]=parça sayısı.
        assert_eq!(r[..13], [0, 0x05, 0xAA, 0x55, 0, 0, 0, 0, 0, 0x00, 0x04, 0, 0]);
    }

    #[test]
    fn vektor_ve_tanimlayici() {
        let mut v = vec![0xFFu8; FLASH_BOYU];
        assert!(vektor_denetle(&v).is_err(), "silinmiş flash");
        v[..8].copy_from_slice(&[0x00, 0x03, 0x00, 0x20, 0x91, 0x01, 0, 0]);
        assert!(vektor_denetle(&v).is_ok());
        v[4] = 0x90; // Thumb biti yok
        assert!(vektor_denetle(&v).is_err());
        assert!(vektor_denetle(&v[..FLASH_BOYU - RAPOR]).is_err(), "eksik boy");
        assert!(!usb_tanimlayicisi_var(&v, VID, QMK_PID));
        v[0x100..0x10C].copy_from_slice(&[0x12, 0x01, 0, 2, 0, 0, 0, 0x40, 0x45, 0x0C, 0x04, 0x51]);
        assert!(usb_tanimlayicisi_var(&v, VID, QMK_PID));
        assert!(!usb_tanimlayicisi_var(&v, VID, PID));
    }

    #[test]
    fn ozet_icerige_bagli() {
        let a = vec![1u8; 64];
        let mut b = a.clone();
        assert_eq!(ozet(&a), ozet(&b));
        b[63] = 2;
        assert_ne!(ozet(&a), ozet(&b));
    }

    /// Gerçek dosyalarla (sadece yerindeyse; `re/` git'e eklenmiyor). Çalışma klasörünü değiştiren tek test.
    #[test]
    fn gercek_imajlar() {
        let kok = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if !kok.join(FABRIKA_IMAJI).is_file() {
            return;
        }
        std::env::set_current_dir(&kok).unwrap();
        let fabrika = fs::read(FABRIKA_IMAJI).unwrap();
        vektor_denetle(&fabrika).expect("fabrika imajı denetimden geçmeli");
        assert!(usb_tanimlayicisi_var(&fabrika, VID, PID), "stok tanımlayıcısı 0C45:5004");

        if en_son_ontest().is_some() {
            let stok = stok_imaji().expect("stok imajı kurulmalı");
            if let Some(t) = son_bilgi_toplami() {
                assert_eq!(stok.toplam, t, "stok imajı = ön testte bootloader'dan okunan flash");
            }
        }
        let qmk = Path::new(QMK_KLASORU).join("pusat_k3pro_pusat.bin");
        if qmk.is_file() {
            let i = qmk_imaji(&qmk).expect("bizim QMK imajı kabul edilmeli");
            assert_eq!(i.veri.len(), FLASH_BOYU);
        }
        let k582 = Path::new(QMK_KLASORU).join("redragon_k582_default.bin");
        if k582.is_file() {
            assert!(qmk_imaji(&k582).is_err(), "başka klavyenin imajı reddedilmeli");
        }
        assert!(qmk_imaji(Path::new(FABRIKA_IMAJI)).is_err(), "klasör dışı dosya reddedilmeli");
    }
}
