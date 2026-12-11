//! QMK kurulum sihirbazı (`qmk-kurulum.exe`): klavyeye QMK yükler, QMK'yı yeniden yükler ya da orijinal Monster
//! yazılımına döndürür. Komut satırı aracındaki adımların (`crate::bootloader`) tek onayla yapılan hali; komut
//! satırında elle bakılan denetimler burada kodda zorunlu. Arayüz uygulamasıyla ilgisi yok (`docs/GUVENLIK.md`).
//!
//! Güvenlik:
//! - Klavyeye bir şey gönderilmeden önce her şey hazır ve denetlenmiş olur: QMK imajı (bilinen SHA-256),
//!   fabrika imajı (Monster'ın paketinden okunur, paket çalıştırılmaz; bilinen SHA-256) ve ayar yedeği.
//! - Stoktan gelince bootloader'daki 64 KB toplamı = fabrika imajı + yedeklenen ayarlar olmalı: klavyedeki içerik
//!   bayt bayt biliniyor, stoka dönüş onu aynen geri yazabilir. Tutmazsa hiçbir şey yazılmadan klavye eski
//!   haline döndürülür.
//! - Bootloader'a geçtikten sonra kullanıcıdan hiçbir şey istenmez (klavye çalışmıyor). Yazma sırasında konsola
//!   yazılmaz ve fareyle seçim kapalıdır (seçim konsolu, dolayısıyla yazmayı durdurabilir); Ctrl+C yok sayılır.
//! - Yazma yarıda kalırsa bootloader komut moduna döndürülüp baştan yazılır (en çok 3 deneme). Olmazsa iz
//!   dosyası kalır; sihirbaz yeniden açılınca aynı imajı yazmayı sürdürür.
//! - `--deneme`: bütün denetimler yapılır, klavyeye sadece okuma gider; bootloader'a hiçbir şey gönderilmez.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use hidapi::{HidApi, HidDevice};
use pusat_core::canli::Canli;
use pusat_core::cihaz::{PID as STOK_PID, VID, orijinal_program_acik};
use pusat_core::{Alan, Klavye};
use sha2::{Digest, Sha256};

use crate::bootloader::{self as boot, BootKomutu, Sonuc};
use crate::monster;

const SURUM: &str = env!("CARGO_PKG_VERSION");

/// Sihirbazın yanında duran QMK imajı.
const QMK_DOSYASI: &str = "pusat_k3pro_qmk.bin";

struct BilinenQmk {
    sha: &'static str,
    surum: u32,
}

/// Sihirbazın yazdığı QMK imajları (`pusat` keymap, `tools/yol2/wsl_derle.sh` çıktısı). Listede olmayan dosya
/// yazılmaz; kendi derlediğini yüklemek isteyen komut satırı aracını kullanır.
const BILINEN_QMK: &[BilinenQmk] =
    &[BilinenQmk { sha: "d99ed9d13141a023970b20b907b6b80af87d911fbce8e2ec857dd5163c20ee2b", surum: 6 }];

/// Monster'ın güncelleme paketi ve içindeki fabrika imajının SHA-256'sı (toplamı `0x74CC`).
const PAKET_ADI: &str = "Upgrade Package.exe";
/// Monster'ın paketi indirdiği sayfa ("Sürücüler" → K3 Pro Mekanik Oyuncu Klavyesi).
const PAKET_SAYFASI: &str = "https://support.monsternotebook.com/tr/product/pusat-k3-pro-mekanik-oyuncu-klavyesi/drivers-and-downloads/";
const FABRIKA_SHA: &str = "f5c413582e856dc79932d4bd818c43b37a17559456e217c9fb24f8e2d6d95066";

/// `%APPDATA%\local.pusat-k3.ayar\qmk-kurulum\` (arayüzün klasörünün altında).
const VERI_KLASORU: &str = "local.pusat-k3.ayar";
const ALT_KLASOR: &str = "qmk-kurulum";
const FABRIKA_DOSYASI: &str = "fabrika.bin";
/// Yazma başlarken oluşur, doğrulanınca silinir.
const IZ_DOSYASI: &str = "yazma_dogrulanmadi.txt";

/// Açıkken kurulum yapılmayan program (klavyeyle konuşur). Kendi yerini `PROGRAM_YOLU`'na yazar
/// (`app/src-tauri/src/main.rs`); sihirbaz iş bitince onu yeniden açar.
const ARAYUZ_PROGRAMI: &str = "pusat-k3.exe";
const PROGRAM_YOLU: &str = "program_yolu.txt";

/// Yarıda kalan yazma için en çok deneme.
const DENEME_SAYISI: usize = 3;

/// Bootloader komut moduna dönerken en çok bu kadar beklenir.
const ESITLEME_SURESI: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tur {
    Qmk,
    Stok,
}

impl Tur {
    fn pid(self) -> u16 {
        match self {
            Tur::Qmk => boot::QMK_PID,
            Tur::Stok => STOK_PID,
        }
    }

    fn kod(self) -> &'static str {
        match self {
            Tur::Qmk => "qmk",
            Tur::Stok => "stok",
        }
    }
}

/// Yazılacak 64 KB.
struct Imaj {
    tur: Tur,
    veri: Vec<u8>,
    sha: String,
    /// Stok imajında ayarların alındığı yedek klasörü (yoksa fabrika ayarları).
    yedek: Option<PathBuf>,
}

/// Ekran: kritik bölümde (bootloader'dayken) fareyle seçim ve Ctrl+C kapalı.
#[cfg(windows)]
mod konsol {
    type Tutamak = *mut core::ffi::c_void;
    type Isleyici = unsafe extern "system" fn(u32) -> i32;

    unsafe extern "system" {
        fn GetStdHandle(n: u32) -> Tutamak;
        fn GetConsoleMode(h: Tutamak, m: *mut u32) -> i32;
        fn SetConsoleMode(h: Tutamak, m: u32) -> i32;
        fn SetConsoleCtrlHandler(f: Option<Isleyici>, ekle: i32) -> i32;
    }

    const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    const ENABLE_QUICK_EDIT_MODE: u32 = 0x0040;
    const ENABLE_EXTENDED_FLAGS: u32 = 0x0080;

    pub struct Kritik {
        eski: Option<u32>,
    }

    impl Kritik {
        pub fn basla() -> Self {
            // SAFETY: belgelenmiş Win32 çağrıları; tutamak ve işaretçi geçerli.
            unsafe {
                SetConsoleCtrlHandler(None, 1);
                let h = GetStdHandle(STD_INPUT_HANDLE);
                let mut m = 0;
                let eski = (GetConsoleMode(h, &mut m) != 0).then_some(m);
                if let Some(m) = eski {
                    SetConsoleMode(h, (m & !ENABLE_QUICK_EDIT_MODE) | ENABLE_EXTENDED_FLAGS);
                }
                Kritik { eski }
            }
        }
    }

    impl Drop for Kritik {
        fn drop(&mut self) {
            // SAFETY: yukarıdakiyle aynı.
            unsafe {
                if let Some(m) = self.eski {
                    SetConsoleMode(GetStdHandle(STD_INPUT_HANDLE), m);
                }
                SetConsoleCtrlHandler(None, 0);
            }
        }
    }
}

#[cfg(not(windows))]
mod konsol {
    pub struct Kritik;

    impl Kritik {
        pub fn basla() -> Self {
            Kritik
        }
    }
}

struct Ortam {
    /// Yedekler, fabrika imajı, iz ve günlük.
    klasor: PathBuf,
    /// Sihirbazın klasörü (QMK imajı burada).
    exe_klasoru: PathBuf,
    deneme: bool,
    /// Exe'nin üstüne bırakılan dosya ya da klasör.
    paket_arg: Option<PathBuf>,
}

fn simdi() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn sha256_hex(d: &[u8]) -> String {
    Sha256::digest(d).iter().map(|b| format!("{b:02x}")).collect()
}

fn veri_klasoru() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(VERI_KLASORU).join(ALT_KLASOR))
}

/// Kurulum bitince Pusat K3 programını yeniden açar (sihirbaz başta kapattırmıştı). Programın yeri
/// bilinmiyorsa ne yapılacağını söyler.
fn programi_ac(o: &Ortam) {
    let yol = o
        .klasor
        .parent()
        .and_then(|k| fs::read_to_string(k.join(PROGRAM_YOLU)).ok())
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.is_file() && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(ARAYUZ_PROGRAMI)));
    if program_acik(ARAYUZ_PROGRAMI) {
        return;
    }
    let ac = |p: PathBuf| {
        let mut komut = std::process::Command::new(&p);
        if let Some(k) = p.parent() {
            komut.current_dir(k);
        }
        komut.spawn().map(|_| p)
    };
    match yol.map(ac) {
        Some(Ok(p)) => {
            o.gunluk(&format!("program açıldı: {}", p.display()));
            println!("  Pusat K3 programı yeniden açıldı.");
        }
        _ => println!(
            "  Pusat K3 programını açın ({ARAYUZ_PROGRAMI}). Henüz yoksa sürümler sayfasındaki PusatK3 zip'ini\n  indirin; canlı ışıklar ve tasarımlar program üzerinden yönetilir."
        ),
    }
}

/// Soruyu yazar, bir satır okur. Girdi kapandıysa `None`.
fn satir_oku(soru: &str) -> Option<String> {
    print!("{soru}");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    match std::io::stdin().read_line(&mut s) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(s.trim().to_string()),
    }
}

/// [`satir_oku`]; girdi kapandıysa boş.
fn sor(soru: &str) -> String {
    satir_oku(soru).unwrap_or_default()
}

/// Kullanıcının İndirilenler klasörü.
fn indirilenler() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join("Downloads"))
}

/// Dosya seçme penceresi (Windows'un kendi "Aç" penceresi). Vazgeçilirse `None`.
#[cfg(windows)]
fn dosya_sec(baslik: &str, baslangic: Option<&Path>) -> Option<PathBuf> {
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::ptr::{null, null_mut};

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut c_void,
        h_instance: *mut c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: *mut c_void,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }
    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(ayrilmis: *mut c_void, kip: u32) -> i32;
    }
    unsafe extern "system" {
        fn GetConsoleWindow() -> *mut c_void;
    }
    const OFN_NOCHANGEDIR: u32 = 0x0008;
    const OFN_HIDEREADONLY: u32 = 0x0004;
    const OFN_PATHMUSTEXIST: u32 = 0x0800;
    const OFN_FILEMUSTEXIST: u32 = 0x1000;
    const OFN_EXPLORER: u32 = 0x0008_0000;
    const COINIT_APARTMENTTHREADED: u32 = 0x2;

    let filtre: Vec<u16> =
        "Monster paketi (*.zip, Upgrade Package.exe)\0*.zip;Upgrade Package.exe\0Bütün dosyalar\0*.*\0\0"
            .encode_utf16()
            .collect();
    let baslik: Vec<u16> = baslik.encode_utf16().chain(Some(0)).collect();
    let klasor: Option<Vec<u16>> = baslangic.map(|p| p.as_os_str().encode_wide().chain(Some(0)).collect());
    let mut tampon = vec![0u16; 4096];
    // SAFETY: belgelenmiş Win32 çağrıları; yapı ve tamponlar çağrı boyunca yaşıyor, uzunluklar doğru.
    unsafe {
        CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        let mut ofn = OpenFileNameW {
            l_struct_size: size_of::<OpenFileNameW>() as u32,
            hwnd_owner: GetConsoleWindow(),
            h_instance: null_mut(),
            lpstr_filter: filtre.as_ptr(),
            lpstr_custom_filter: null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: tampon.as_mut_ptr(),
            n_max_file: tampon.len() as u32,
            lpstr_file_title: null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: klasor.as_ref().map_or(null(), |k| k.as_ptr()),
            lpstr_title: baslik.as_ptr(),
            flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: null(),
            l_cust_data: 0,
            lpfn_hook: null_mut(),
            lp_template_name: null(),
            pv_reserved: null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        if GetOpenFileNameW(&mut ofn) == 0 {
            return None;
        }
    }
    let n = tampon.iter().position(|&c| c == 0).unwrap_or(tampon.len());
    Some(PathBuf::from(OsString::from_wide(&tampon[..n])))
}

#[cfg(not(windows))]
fn dosya_sec(_baslik: &str, _baslangic: Option<&Path>) -> Option<PathBuf> {
    None
}

fn onay(kelime: &str) -> bool {
    println!();
    sor(&format!("  Başlamak için {kelime} yazıp Enter'a basın (vazgeçmek için sadece Enter): ")).to_uppercase() == kelime
}

fn vazgecildi() -> Box<dyn std::error::Error> {
    "Vazgeçildi. Klavyeye hiçbir şey gönderilmedi.".into()
}

/// `tasklist` ile, konsol penceresi açmadan.
fn program_acik(ad: &str) -> bool {
    let mut komut = std::process::Command::new("tasklist");
    komut.args(["/FI", &format!("IMAGENAME eq {ad}"), "/NH", "/FO", "CSV"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        komut.creation_flags(0x0800_0000);
    }
    komut.output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&ad.to_lowercase()))
}

fn pid_var(api: &HidApi, pid: u16) -> bool {
    api.device_list().any(|d| d.vendor_id() == VID && d.product_id() == pid)
}

/// Koşul tutana kadar cihaz listesini yeniler. Süre dolarsa `false`.
fn bekle(api: &mut HidApi, sure: Duration, kosul: impl Fn(&HidApi) -> bool) -> Sonuc<bool> {
    let son = Instant::now() + sure;
    loop {
        api.refresh_devices()?;
        if kosul(api) {
            return Ok(true);
        }
        if Instant::now() >= son {
            return Ok(false);
        }
        sleep(Duration::from_millis(250));
    }
}

/// Klavye istenen yazılımla açıldı ve konuşuyor mu (sadece okuma: QMK'da MERHABA, stokta yetenek okuması).
fn acildi_mi(api: &HidApi, tur: Tur) -> bool {
    pid_var(api, tur.pid())
        && match tur {
            Tur::Qmk => Canli::ac(api).and_then(|c| c.merhaba()).is_ok(),
            Tur::Stok => Klavye::ac(api).and_then(|k| k.yetenekleri_oku()).is_ok(),
        }
}

/// Klasörde (ve altında) Monster paketini arar: `Upgrade Package.exe` ya da Monster'ın zip'i.
fn paketleri_ara(klasor: &Path, derinlik: u32, bulunan: &mut Vec<PathBuf>, bakilan: &mut usize) {
    let Ok(girdiler) = fs::read_dir(klasor) else { return };
    for g in girdiler.flatten() {
        *bakilan += 1;
        if *bakilan > 20_000 {
            return;
        }
        let yol = g.path();
        if yol.is_dir() {
            if derinlik > 0 {
                paketleri_ara(&yol, derinlik - 1, bulunan, bakilan);
            }
        } else if g.file_name().to_string_lossy().eq_ignore_ascii_case(PAKET_ADI) || monster_zipi_mi(&yol) {
            bulunan.push(yol);
        }
    }
}

/// Adında "pusat" ya da "k3" geçen arşiv mi (verilen uzantılardan biriyle).
fn pusat_arsivi_mi(yol: &Path, uzantilar: &[&str]) -> bool {
    let ad = yol.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    uzantilar.iter().any(|u| ad.ends_with(u)) && (ad.contains("pusat") || ad.contains("k3"))
}

/// Monster'ın indirdiği zip olabilir mi (ör. `pusatk3driver.zip`). İçine sonra bakılır.
fn monster_zipi_mi(yol: &Path) -> bool {
    pusat_arsivi_mi(yol, &[".zip"]) && fs::metadata(yol).is_ok_and(|m| m.len() < 200 << 20)
}

/// İndirilenler'de okuyamadığımız biçimde (rar, 7z) bir Pusat arşivi (ipucu için).
fn ayiklanmamis_paket(klasor: &Path) -> Option<PathBuf> {
    fs::read_dir(klasor).ok()?.flatten().map(|g| g.path()).find(|p| pusat_arsivi_mi(p, &[".rar", ".7z"]))
}

/// `Upgrade Package.exe`'den ya da onu içeren zip'ten fabrika imajını okur (çalıştırmadan).
fn paketten_oku(yol: &Path) -> Result<Vec<u8>, String> {
    let mut d = fs::read(yol).map_err(|e| format!("{} okunamadı ({e})", yol.display()))?;
    if d.starts_with(b"PK") {
        d = monster::zipten_oku(&d, PAKET_ADI).map_err(|e| format!("{}: {e}", yol.display()))?;
    }
    let fw = monster::rcdata(&d, monster::FIRMWARE_KAYNAGI).map_err(|e| format!("{}: {e}", yol.display()))?;
    if sha256_hex(&fw) != FABRIKA_SHA {
        return Err(format!(
            "{}: içindeki firmware tanınmıyor (başka bir klavyenin ya da sürümün paketi olabilir)",
            yol.display()
        ));
    }
    Ok(fw)
}

impl Ortam {
    fn kur(deneme: bool, paket_arg: Option<PathBuf>) -> Sonuc<Self> {
        let klasor = veri_klasoru().ok_or("APPDATA klasörü bulunamadı")?;
        fs::create_dir_all(&klasor)?;
        let exe_klasoru = std::env::current_exe()?.parent().ok_or("programın klasörü bulunamadı")?.to_path_buf();
        Ok(Ortam { klasor, exe_klasoru, deneme, paket_arg })
    }

    fn gunluk(&self, satir: &str) {
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(self.klasor.join("gunluk.txt")) {
            let _ = writeln!(f, "{} {satir}", simdi());
        }
    }

    fn qmk_imaji(&self) -> Sonuc<(Imaj, u32)> {
        let yol = self.exe_klasoru.join(QMK_DOSYASI);
        let veri = fs::read(&yol).map_err(|_| {
            format!(
                "QMK dosyası ({QMK_DOSYASI}) bu programın yanında bulunamadı. Zip'teki bütün dosyaları aynı \
                 klasöre çıkarın (zip'e sağ tıklayın → Tümünü ayıkla) ve sihirbazı oradan açın."
            )
        })?;
        let sha = sha256_hex(&veri);
        let surum = BILINEN_QMK
            .iter()
            .find(|b| b.sha == sha)
            .map(|b| b.surum)
            .ok_or_else(|| format!("{QMK_DOSYASI} tanınmıyor (bozuk ya da değiştirilmiş). Zip'i yeniden indirin."))?;
        boot::vektor_denetle(&veri)?;
        if !boot::usb_tanimlayicisi_var(&veri, VID, boot::QMK_PID) {
            return Err(format!("{QMK_DOSYASI} bu klavye için değil").into());
        }
        Ok((Imaj { tur: Tur::Qmk, veri, sha, yedek: None }, surum))
    }

    /// Fabrika imajı: daha önce kaydedildiyse oradan, yoksa Monster'ın paketinden (paket çalıştırılmaz).
    fn fabrika_imaji(&self) -> Sonuc<Vec<u8>> {
        let kayitli = self.klasor.join(FABRIKA_DOSYASI);
        if let Ok(f) = fs::read(&kayitli)
            && sha256_hex(&f) == FABRIKA_SHA
        {
            println!("  Fabrika yazılımı: daha önce kaydedilmiş kopya, doğrulandı.");
            return Ok(f);
        }
        let mut adaylar = Vec::new();
        if let Some(p) = &self.paket_arg {
            if p.is_dir() {
                paketleri_ara(p, 3, &mut adaylar, &mut 0);
            } else {
                adaylar.push(p.clone());
            }
        }
        paketleri_ara(&self.exe_klasoru, 3, &mut adaylar, &mut 0);
        let indirilen = indirilenler();
        if let Some(k) = &indirilen {
            paketleri_ara(k, 3, &mut adaylar, &mut 0);
        }
        for a in &adaylar {
            match paketten_oku(a) {
                Ok(f) => return self.fabrikayi_kaydet(f, a),
                Err(e) => println!("  {e}"),
            }
        }
        println!();
        println!("  Orijinal yazılıma dönüş yolunu hazır tutmak için Monster'ın kendi paketi gerekiyor (sadece");
        println!("  bu ilk kurulumda). Monster'ın destek sayfasında \"Sürücüler\" altındaki K3 Pro paketini");
        println!("  indirin; zip'i ayıklamanız ya da bir şey kurmanız gerekmez. Paket sadece okunur, çalıştırılmaz.");
        println!("    {PAKET_SAYFASI}");
        if let Some(z) = indirilen.as_deref().and_then(ayiklanmamis_paket) {
            println!("  İndirilenler'de bir Pusat arşivi var ama biçimini okuyamıyorum: {}", z.display());
            println!("  Ona sağ tıklayıp ayıklayın, sonra içindeki \"{PAKET_ADI}\" dosyasını seçin.");
        }
        loop {
            println!();
            let Some(s) = satir_oku(
                "  İndirdiğiniz zip'i (ya da içindeki Upgrade Package.exe'yi) seçmek için Enter'a basın.\n  Dosyayı bu pencereye sürükleyip Enter da olur; vazgeçmek için V: ",
            ) else {
                return Err(vazgecildi());
            };
            let s = s.trim_matches(|c: char| c == '"' || c == '\'' || c.is_whitespace());
            if s.eq_ignore_ascii_case("v") {
                return Err(vazgecildi());
            }
            let yol = if s.is_empty() {
                match dosya_sec("Monster'ın paketini seçin (zip ya da Upgrade Package.exe)", indirilen.as_deref()) {
                    Some(p) => p,
                    None => {
                        println!("  Dosya seçilmedi.");
                        continue;
                    }
                }
            } else {
                PathBuf::from(s)
            };
            let mut adaylar = Vec::new();
            if yol.is_dir() {
                paketleri_ara(&yol, 3, &mut adaylar, &mut 0);
                if adaylar.is_empty() {
                    println!("  Bu klasörde \"{PAKET_ADI}\" yok.");
                }
            } else {
                adaylar.push(yol);
            }
            for a in &adaylar {
                match paketten_oku(a) {
                    Ok(f) => return self.fabrikayi_kaydet(f, a),
                    Err(e) => println!("  {e}"),
                }
            }
        }
    }

    fn fabrikayi_kaydet(&self, f: Vec<u8>, kaynak: &Path) -> Sonuc<Vec<u8>> {
        fs::write(self.klasor.join(FABRIKA_DOSYASI), &f)?;
        self.gunluk(&format!("fabrika imajı okundu: {}", kaynak.display()));
        println!("  Fabrika yazılımı Monster paketinden okundu ve doğrulandı:");
        println!("    {}", kaynak.display());
        Ok(f)
    }

    /// En son ayar yedeği (`yedek_<zaman>`).
    fn son_yedek(&self) -> Option<PathBuf> {
        fs::read_dir(&self.klasor)
            .ok()?
            .flatten()
            .map(|g| g.path())
            .filter(|p| p.is_dir())
            .filter_map(|p| {
                let zaman: u64 = p.file_name()?.to_str()?.strip_prefix("yedek_")?.parse().ok()?;
                Some((zaman, p))
            })
            .max_by_key(|(z, _)| *z)
            .map(|(_, p)| p)
    }

    /// Fabrika imajı + verilen yedeğin ayarları (yedek yoksa fabrika ayarları).
    fn stok_imaji(&self, fabrika: &[u8], yedek: Option<PathBuf>) -> Sonuc<Imaj> {
        let mut veri = fabrika.to_vec();
        if let Some(y) = &yedek {
            let baslik = fs::read(y.join("yetenek.bin"))?;
            let ayar = fs::read(y.join("ayar.bin"))?;
            if ayar.len() != boot::AYAR_BOYU || veri.get(boot::BASLIK_FLASH..boot::BASLIK_FLASH + baslik.len()) != Some(&baslik[..]) {
                return Err(format!("ayar yedeği bozuk: {}", y.display()).into());
            }
            veri[boot::AYAR_FLASH..boot::AYAR_FLASH + boot::AYAR_BOYU].copy_from_slice(&ayar);
        }
        boot::vektor_denetle(&veri)?;
        if !boot::usb_tanimlayicisi_var(&veri, VID, STOK_PID) {
            return Err("fabrika imajında klavyenin USB kimliği yok".into());
        }
        let sha = sha256_hex(&veri);
        Ok(Imaj { tur: Tur::Stok, veri, sha, yedek })
    }

    fn iz_yaz(&self, imaj: &Imaj) -> Sonuc {
        let yedek = imaj.yedek.as_ref().map_or("-".to_string(), |y| y.display().to_string());
        fs::write(self.klasor.join(IZ_DOSYASI), format!("{}\n{}\n{yedek}\n{}\n", imaj.tur.kod(), imaj.sha, simdi()))?;
        Ok(())
    }

    /// (tür, SHA-256, yedek klasörü).
    fn iz_oku(&self) -> Option<(Tur, String, Option<PathBuf>)> {
        let icerik = fs::read_to_string(self.klasor.join(IZ_DOSYASI)).ok()?;
        let s: Vec<&str> = icerik.lines().map(str::trim).collect();
        let tur = match *s.first()? {
            "qmk" => Tur::Qmk,
            "stok" => Tur::Stok,
            _ => return None,
        };
        let yedek = s.get(2).filter(|y| **y != "-").map(PathBuf::from);
        Some((tur, s.get(1)?.to_string(), yedek))
    }

    fn iz_sil(&self) {
        let _ = fs::remove_file(self.klasor.join(IZ_DOSYASI));
    }
}

pub fn calistir() -> ExitCode {
    let mut deneme = false;
    let mut paket_arg = None;
    for a in std::env::args_os().skip(1) {
        if a == "--deneme" {
            deneme = true;
        } else {
            paket_arg = Some(PathBuf::from(a));
        }
    }
    println!();
    println!("  Pusat K3 Pro · QMK kurulum sihirbazı {SURUM}");
    println!("  ------------------------------------------------");
    println!("  Klavyenize açık kaynak QMK firmware'ini yükler ya da orijinal Monster yazılımına");
    println!("  geri döndürür. Resmi değildir, Monster ile bağlantısı yoktur; kendi sorumluluğunuzda");
    println!("  kullanın.");
    if deneme {
        println!("  DENEME: her şey denetlenir ama klavyeye sadece okuma gönderilir.");
    }
    println!();

    let sonuc = Ortam::kur(deneme, paket_arg).and_then(|o| {
        let s = ana(&o);
        if let Err(e) = &s {
            o.gunluk(&format!("durdu: {e}"));
        }
        s
    });
    let kod = match sonuc {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            println!();
            println!("  DURDU: {e}");
            ExitCode::FAILURE
        }
    };
    if let Some(k) = veri_klasoru() {
        println!();
        println!("  Yedekler ve kayıt: {}", k.display());
    }
    println!();
    sor("  Kapatmak için Enter'a basın.");
    kod
}

fn ana(o: &Ortam) -> Sonuc {
    let mut uyari = Vec::new();
    if orijinal_program_acik() {
        uyari.push("Monster'ın orijinal klavye programı açık. Kapatın (saat yanındaki simgesinden de).");
    }
    if program_acik(ARAYUZ_PROGRAMI) {
        uyari.push("Pusat K3 programı açık. Saat yanındaki simgesine sağ tıklayıp Çık deyin.");
    }
    if !uyari.is_empty() {
        if !o.deneme {
            return Err(format!("{}\n  Sonra sihirbazı yeniden açın.", uyari.join("\n  ")).into());
        }
        for u in uyari {
            println!("  (deneme, yine de devam) {u}");
        }
    }

    let program_biliniyor = o.klasor.parent().is_some_and(|k| k.join(PROGRAM_YOLU).is_file());
    if !program_biliniyor {
        println!("  Not: Pusat K3 programı bu bilgisayarda henüz açılmamış görünüyor. QMK'nın canlı ışıkları ve");
        println!("  tasarımları o programla yönetilir; önce onu kurmanızı öneririz. Yine de devam edebilirsiniz.");
        println!();
    }

    let mut api = HidApi::new()?;
    if let Some(iz) = o.iz_oku() {
        return yarim_kalani_surdur(o, &mut api, iz);
    }
    if boot::bootloader_var(&api) {
        return bootloaderdan_cik(o, &mut api);
    }
    if boot::qmk_var(&api) {
        return qmk_menusu(o, &mut api);
    }
    if boot::stok_var(&api) {
        return qmk_kur(o, &mut api);
    }
    Err("Klavye bulunamadı. USB kablosunun takılı olduğundan emin olup sihirbazı yeniden açın.".into())
}

// ---------------------------------------------------------------------------------------------------------
// Orijinal yazılımdan QMK'ya
// ---------------------------------------------------------------------------------------------------------

fn qmk_kur(o: &Ortam, api: &mut HidApi) -> Sonuc {
    println!("  Klavye bulundu: orijinal Monster yazılımı çalışıyor.");
    println!();
    println!("  [1/3] QMK dosyası");
    let (qmk, surum) = o.qmk_imaji()?;
    println!("  QMK sürüm {surum}, doğrulandı.");
    println!();
    println!("  [2/3] Fabrika yazılımı (orijinale dönüş için)");
    let fabrika = o.fabrika_imaji()?;
    println!();
    println!("  [3/3] Klavyenin ayarları yedekleniyor (sadece okuma)");
    let (yedek, beklenen) = ayarlari_yedekle(o, api, &fabrika)?;
    println!("  Yedek: {}", yedek.display());
    println!();
    println!("  Hazır. Şunlar yapılacak:");
    println!("    1. Klavye yükleme moduna alınır. Kurulum bitene kadar (yaklaşık 20 saniye) klavye");
    println!("       çalışmaz; bu sırada bir şey yazmanız gerekmez.");
    println!("    2. Klavyedeki yazılımın beklenenle bayt bayt aynı olduğu kontrol edilir. Değilse");
    println!("       hiçbir şey yazılmaz ve klavye eski haline döner.");
    println!("    3. QMK yazılır ve doğrulanır.");
    println!("    4. Klavye QMK ile yeniden açılır.");
    println!("  Bu sırada USB kablosuna dokunmayın, bilgisayarı kapatmayın.");
    println!("  Orijinal yazılıma dönmek isterseniz bu sihirbazı yeniden açmanız yeterli.");
    if o.deneme {
        println!();
        println!("  DENEME: burada durdu, bootloader'a hiçbir şey gönderilmedi.");
        return Ok(());
    }
    if !onay("KUR") {
        return Err(vazgecildi());
    }
    o.gunluk(&format!("kur: onaylandı, beklenen toplam {beklenen:04X}, qmk sürüm {surum}"));
    println!();
    stoktan_bootloadera(o, api)?;
    yaz_ve_ac(o, api, &qmk, Some(beklenen))?;
    println!();
    println!("  Kurulum tamam: klavyede QMK çalışıyor.");
    println!("  - Pusat K3 programı QMK'yı kendisi tanır. Canlı ışıklar (LoL, müzik), klavyede kayıtlı");
    println!("    5 tasarım ve 43 efekt orada.");
    println!("  - Orijinal yazılıma dönmek için bu sihirbazı yeniden açıp 2'yi seçin.");
    programi_ac(o);
    Ok(())
}

/// Ayar alanını ve başlığı okur, yedekler; bootloader'da beklenen 64 KB toplamını hesaplar.
fn ayarlari_yedekle(o: &Ortam, api: &HidApi, fabrika: &[u8]) -> Sonuc<(PathBuf, u16)> {
    let k = Klavye::ac(api).map_err(|e| {
        format!("Klavyeyle konuşulamadı ({e}). Klavye çalışmıyorsa USB'den çıkarıp takın ve yeniden deneyin.")
    })?;
    let baslik = k.yetenekleri_oku()?;
    let (ayar, hata) = k.alan_oku(Alan::Ayar, 0, boot::AYAR_BOYU);
    if let Some(e) = hata {
        return Err(format!("ayarlar eksik okundu ({} / {} bayt): {e}", ayar.len(), boot::AYAR_BOYU).into());
    }
    drop(k);
    if baslik.is_empty() || baslik.len() > 0x80 || fabrika[boot::BASLIK_FLASH..boot::BASLIK_FLASH + baslik.len()] != baslik[..] {
        return Err("Klavyenizdeki yazılım Monster paketindekinden farklı bir sürüm. Güvenlik için devam edilmiyor \
                    (orijinal yazılıma dönüş garanti edilemezdi)."
            .into());
    }
    let mut flash = fabrika.to_vec();
    flash[boot::AYAR_FLASH..boot::AYAR_FLASH + boot::AYAR_BOYU].copy_from_slice(&ayar);
    let beklenen = boot::saglama_toplami(&flash);
    let yedek = o.klasor.join(format!("yedek_{}", simdi()));
    fs::create_dir_all(&yedek)?;
    fs::write(yedek.join("yetenek.bin"), &baslik)?;
    fs::write(yedek.join("ayar.bin"), &ayar)?;
    fs::write(yedek.join("beklenen.txt"), format!("beklenen={beklenen:04X}\n"))?;
    o.gunluk(&format!("yedek: {}, beklenen {beklenen:04X}", yedek.display()));
    Ok((yedek, beklenen))
}

/// Sihirli dizi (arayüz 0). Bootloader ya ayrı cihaz (`7040`) olarak görünür ya da bağlantıyı devralır (Windows
/// hâlâ `5004` görür); hangisi olduğu [`yaz_ve_ac`]'taki imzalı sorguyla anlaşılır.
fn stoktan_bootloadera(o: &Ortam, api: &mut HidApi) -> Sonuc {
    println!("  Klavye yükleme moduna alınıyor…");
    let yol = boot::arayuz0_yolu(api)?;
    let gonderim = api.open_path(&yol)?.send_feature_report(&boot::sihirli_rapor());
    // Firmware veri aşamasında atladığı için USB onayı gelmeyebilir; hata beklenebilir.
    o.gunluk(&format!("sihirli dizi: {}", gonderim.err().map_or("gönderildi".to_string(), |e| e.to_string())));
    let bas = Instant::now();
    loop {
        sleep(Duration::from_millis(250));
        api.refresh_devices()?;
        if boot::bootloader_var(api) {
            o.gunluk("7040 göründü");
            return Ok(());
        }
        if bas.elapsed() >= boot::DEVRALMA_BEKLEME && boot::stok_var(api) {
            o.gunluk("7040 yok; bağlantı devralınmış olmalı");
            return Ok(());
        }
        if bas.elapsed() >= boot::GECIS_SURESI {
            return Err("Klavye 30 saniye içinde yeniden görünmedi. Hiçbir şey yazılmadı: klavyeyi çıkarıp takın, \
                        orijinal yazılımla açılır."
                .into());
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// QMK'dan: yeniden yükleme ya da orijinale dönüş
// ---------------------------------------------------------------------------------------------------------

fn qmk_menusu(o: &Ortam, api: &mut HidApi) -> Sonuc {
    println!("  Klavye bulundu: QMK yüklü.");
    println!();
    println!("  Ne yapmak istersiniz?");
    println!("    1  QMK'yı yeniden yükle (bu paketteki sürüm). Klavyede kayıtlı tasarımlar ve efekt");
    println!("       ayarları sıfırlanır; tasarımlar programdaki \"Hepsini kaydet\" ile geri gelir.");
    println!("    2  Orijinal Monster yazılımına geri dön.");
    println!();
    match sor("  Seçiminiz (1 / 2, vazgeçmek için sadece Enter): ").as_str() {
        "1" => qmk_yeniden(o, api),
        "2" => stoka_don(o, api),
        _ => Err(vazgecildi()),
    }
}

fn qmk_yeniden(o: &Ortam, api: &mut HidApi) -> Sonuc {
    println!();
    let (qmk, surum) = o.qmk_imaji()?;
    println!("  QMK sürüm {surum}, doğrulandı.");
    println!();
    println!("  Klavye yükleme moduna alınacak, QMK yeniden yazılıp doğrulanacak (yaklaşık 20 saniye).");
    println!("  Bu sırada klavye çalışmaz; USB kablosuna dokunmayın.");
    if o.deneme {
        println!();
        println!("  DENEME: burada durdu, bootloader'a hiçbir şey gönderilmedi.");
        return Ok(());
    }
    if !onay("KUR") {
        return Err(vazgecildi());
    }
    o.gunluk(&format!("yeniden: onaylandı, qmk sürüm {surum}"));
    println!();
    qmktan_bootloadera(o, api)?;
    yaz_ve_ac(o, api, &qmk, None)?;
    println!();
    println!("  Tamam: QMK yeniden yüklendi. Tasarımlarınızı Pusat K3 programındaki \"Hepsini kaydet\" ile");
    println!("  klavyeye geri yükleyebilirsiniz.");
    programi_ac(o);
    Ok(())
}

fn stoka_don(o: &Ortam, api: &mut HidApi) -> Sonuc {
    println!();
    println!("  Fabrika yazılımı");
    let fabrika = o.fabrika_imaji()?;
    let yedek = o.son_yedek();
    let stok = o.stok_imaji(&fabrika, yedek)?;
    println!();
    match &stok.yedek {
        Some(y) => println!("  Ayarlarınız QMK'dan önce alınan yedekten geri yüklenecek:\n    {}", y.display()),
        None => println!("  Ayar yedeği bulunamadı: klavye fabrika ayarlarıyla açılacak."),
    }
    println!();
    println!("  Klavye yükleme moduna alınacak, orijinal yazılım yazılıp doğrulanacak (yaklaşık 20 saniye).");
    println!("  Bu sırada klavye çalışmaz; USB kablosuna dokunmayın.");
    if o.deneme {
        println!();
        println!("  DENEME: burada durdu, bootloader'a hiçbir şey gönderilmedi.");
        return Ok(());
    }
    if !onay("STOK") {
        return Err(vazgecildi());
    }
    o.gunluk("stoka dönüş: onaylandı");
    println!();
    qmktan_bootloadera(o, api)?;
    yaz_ve_ac(o, api, &stok, None)?;
    println!();
    println!("  Tamam: klavyede orijinal Monster yazılımı çalışıyor. Pusat K3 programı onunla da çalışır");
    println!("  (renk düzenleyici); canlı ışıklar için QMK gerekir.");
    programi_ac(o);
    Ok(())
}

/// QMK raw HID ile bootloader'a. ROM `7040` olarak temiz başlıyor.
fn qmktan_bootloadera(o: &Ortam, api: &mut HidApi) -> Sonuc {
    println!("  Klavye yükleme moduna alınıyor…");
    let kabul = boot::qmk_bootloader_iste(api, false)?;
    o.gunluk(&format!("qmk bootloader isteği: {}", if kabul { "kabul" } else { "cevap yok" }));
    if !bekle(api, boot::GECIS_SURESI, boot::bootloader_var)? {
        return Err("Klavye 30 saniye içinde yükleme moduna geçmedi. Hiçbir şey yazılmadı. Klavye çalışmıyorsa \
                    USB'den çıkarıp takın."
            .into());
    }
    o.gunluk("7040 göründü");
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------
// Bootloader'da: denetim, yazma, açılış
// ---------------------------------------------------------------------------------------------------------

fn yarim_mesaji(neden: &str) -> Box<dyn std::error::Error> {
    format!(
        "Yazma tamamlanamadı ({neden}).\n  Klavyeyi ÇIKARMAYIN, bilgisayarı kapatmayın: klavye yükleme modunda \
         bekliyor. Sihirbazı kapatıp yeniden açın; yazmayı baştan yapacak."
    )
    .into()
}

/// Yarıda kalan bir aktarımdan sonra bootloader'ı komut moduna döndürür. Bootloader eksik parçaları bekliyorsa
/// her sürüm sorgusu bir parça sayılır (içeriği zararsız, sonra zaten baştan yazılıyor); aktarım bitince sorgu
/// cevaplanır.
fn komut_moduna_don(c: &HidDevice) -> Sonuc {
    let son = Instant::now() + ESITLEME_SURESI;
    for _ in 0..boot::FLASH_BOYU / boot::RAPOR + 8 {
        if boot::boot_sorgu(c, BootKomutu::Surum, false).is_ok() {
            return Ok(());
        }
        if Instant::now() >= son {
            break;
        }
    }
    Err("bootloader komut moduna dönmedi".into())
}

/// Bootloader'daki klavyeye imajı yazar, doğrular ve kullanıcı moduna döndürüp açılmasını bekler. `kapi`:
/// yazmadan önce klavyedeki 64 KB toplamı bu olmalı (stoktan gelince); tutmazsa hiçbir şey yazılmadan klavye
/// orijinal yazılıma döndürülür.
fn yaz_ve_ac(o: &Ortam, api: &mut HidApi, imaj: &Imaj, kapi: Option<u16>) -> Sonuc {
    let (c, ayri) = boot::bootloader_bul(api)?;
    let onceki = boot::cip_denetle(&c, false).map_err(|e| {
        o.gunluk(&format!("çip denetimi: {e}"));
        format!(
            "Klavye yükleme moduna geçmedi ya da cevap vermiyor. Hiçbir şey yazılmadı. Klavye çalışmıyorsa \
             USB'den çıkarıp takın.\n  (Ayrıntı: {e})"
        )
    })?;
    o.gunluk(&format!("bootloader: ayrı {ayri}, toplam {onceki:04X}"));
    if let Some(beklenen) = kapi {
        if onceki != beklenen {
            o.gunluk(&format!("kapı: toplam {onceki:04X}, beklenen {beklenen:04X}; yazılmadı"));
            println!("  Kontrol: klavyedeki içerik beklenenden farklı. Hiçbir şey yazılmadı; klavye eski haline");
            println!("  döndürülüyor…");
            let _ = boot::kullanici_moduna_gonder(&c, false);
            drop(c);
            let geldi = bekle(api, boot::GECIS_SURESI, |a| acildi_mi(a, Tur::Stok))?;
            return Err(format!(
                "Klavyedeki içerik beklenenden farklı (ör. klavyeye makro kaydedilmiş olabilir). Güvenlik için QMK \
                 yüklenmedi.{}",
                if geldi { "" } else { "\n  Klavye çalışmıyorsa USB'den çıkarıp takın: hiçbir şey yazılmadı, güvenli." }
            )
            .into());
        }
        println!("  Kontrol: tamam, klavyedeki içerik beklenenle bayt bayt aynı.");
    }

    o.iz_yaz(imaj)?;
    o.gunluk(&format!("yazma başlıyor: {}, {}", imaj.tur.kod(), imaj.sha));
    println!("  Yazılıyor (yaklaşık 10 saniye; kabloya dokunmayın)…");
    let _ = std::io::stdout().flush();
    let baslangic = Instant::now();
    {
        let _kritik = konsol::Kritik::basla();
        let mut deneme = 1;
        loop {
            match boot::flash_yaz(&c, &imaj.veri, false, |_, _| {}) {
                Ok(_) => break,
                Err(y) => {
                    o.gunluk(&format!("deneme {deneme}: yarıda ({} / {}): {}", y.parca, y.toplam, y.neden));
                    if deneme >= DENEME_SAYISI {
                        return Err(yarim_mesaji(&y.neden));
                    }
                    komut_moduna_don(&c).map_err(|e| yarim_mesaji(&format!("{}; {e}", y.neden)))?;
                    deneme += 1;
                }
            }
        }
        o.iz_sil();
        o.gunluk("yazıldı ve doğrulandı");
        if let Some(e) = boot::kullanici_moduna_gonder(&c, false) {
            o.gunluk(&format!("dönüş komutu: {e}"));
        }
    }
    drop(c);
    println!("  Yazıldı ve doğrulandı ({:.1} sn).", baslangic.elapsed().as_secs_f32());
    println!("  Klavye yeniden açılıyor…");
    acilisi_bekle(o, api, imaj.tur)
}

fn acilisi_bekle(o: &Ortam, api: &mut HidApi, tur: Tur) -> Sonuc {
    let mut geldi = bekle(api, boot::GECIS_SURESI, |a| acildi_mi(a, tur))?;
    if !geldi {
        println!("  Klavye kendiliğinden açılmadı. USB'den çıkarıp yeniden takın (yazma doğrulandı, güvenli).");
        geldi = bekle(api, Duration::from_secs(120), |a| acildi_mi(a, tur))?;
    }
    if !geldi {
        o.gunluk("açılış görülmedi");
        return Err("Klavye 2 dakika içinde görünmedi. Çıkarıp takın; sorun sürerse sihirbazı yeniden açın.".into());
    }
    o.gunluk(&format!("açıldı: {}", tur.kod()));
    match tur {
        Tur::Qmk => println!("  Klavye QMK ile açıldı."),
        Tur::Stok => println!("  Klavye orijinal yazılımla açıldı."),
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------
// Sihirbaz açılırken klavye bootloader'daysa
// ---------------------------------------------------------------------------------------------------------

/// Yazma izi yok: flash'a bu sihirbaz dokunmadı, klavye normale döndürülür (klavye çalışmadığı için soru yok).
fn bootloaderdan_cik(o: &Ortam, api: &mut HidApi) -> Sonuc {
    println!("  Klavye yükleme modunda bulundu (yarım kalmış bir yazma yok). Normal moda döndürülüyor…");
    if o.deneme {
        println!("  DENEME: burada durdu.");
        return Ok(());
    }
    {
        let (c, _) = boot::bootloader_bul(api)?;
        boot::cip_denetle(&c, false)?;
        let _ = boot::kullanici_moduna_gonder(&c, false);
    }
    o.gunluk("açılışta bootloader: normale döndürüldü");
    let gelen = bekle(api, boot::GECIS_SURESI, |a| acildi_mi(a, Tur::Qmk) || acildi_mi(a, Tur::Stok))?;
    if !gelen {
        return Err("Klavye geri gelmedi. USB'den çıkarıp takın, sonra sihirbazı yeniden açın.".into());
    }
    println!("  Klavye normal modda. Kurulum için sihirbazı yeniden açın.");
    Ok(())
}

/// Önceki yazma doğrulanmadan kesildi. Klavye normal çalışıyorsa iz silinir; bootloader'daysa aynı imaj
/// (QMK'da bu paketteki, stokta aynı yedekle) 10 sn sonra soru sorulmadan yeniden yazılır.
fn yarim_kalani_surdur(o: &Ortam, api: &mut HidApi, (tur, sha, yedek): (Tur, String, Option<PathBuf>)) -> Sonuc {
    if acildi_mi(api, Tur::Qmk) || acildi_mi(api, Tur::Stok) {
        o.iz_sil();
        o.gunluk("eski yazma izi: klavye normal çalışıyor, iz silindi");
        println!("  (Önceki bir yazmanın kaydı vardı; klavye normal çalışıyor, kayıt temizlendi.)");
        println!();
        return ana(o);
    }
    println!("  Önceki bir yazma yarım kalmış; klavye yükleme modunda bekliyor olmalı.");
    let imaj = match tur {
        Tur::Qmk => o.qmk_imaji()?.0,
        Tur::Stok => {
            let s = o.stok_imaji(&o.fabrika_imaji()?, yedek)?;
            if s.sha != sha {
                return Err("orijinal yazılımın yedeği değişmiş; yeniden kurulamıyor".into());
            }
            s
        }
    };
    if !boot::bootloader_var(api) && !boot::stok_var(api) {
        return Err("Klavye görünmüyor. Klavye yarım yazılmış olabilir: USB'den çıkardıysanız yeniden takıp \
                    sihirbazı yeniden açın."
            .into());
    }
    if o.deneme {
        println!("  DENEME: burada durdu.");
        return Ok(());
    }
    println!("  10 saniye içinde yeniden yazılacak. Vazgeçmek için pencereyi kapatın.");
    sleep(Duration::from_secs(10));
    o.gunluk(&format!("yarım kalan yazma sürdürülüyor: {}", tur.kod()));
    yaz_ve_ac(o, api, &imaj, None)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn bilinen_qmk_imaji() {
        // Sadece derleme çıktısı yerindeyse (re/ git'e eklenmiyor).
        let yol = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../re/yol2/derleme/pusat_k3pro_pusat.bin");
        if let Ok(v) = fs::read(yol) {
            assert!(BILINEN_QMK.iter().any(|b| b.sha == sha256_hex(&v)), "yayınlanan imaj listede olmalı");
        }
    }

    #[test]
    fn fabrika_ozeti() {
        let yol = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../re/firmware/firmware.bin");
        if let Ok(v) = fs::read(yol) {
            assert_eq!(sha256_hex(&v), FABRIKA_SHA);
            assert_eq!(boot::saglama_toplami(&v), boot::FABRIKA_TOPLAMI);
        }
    }

    #[test]
    fn ozet_bicimi() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }
}
