//! Kaynak yöneticisi: klavyede hangi tasarım seçiliyse ona bağlı kaynağı çalıştırır ve kareleri hakeme verir.
//! Hangi M'nin hangi kaynağa bağlı olduğu Ayarlar'da (`crate::ayarlar`; varsayılan M1 LoL, MR
//! müzik).
//! - LoL (`crate::lol`): maç başlayınca klavye LoL'a bağlı M'ye geçer (Ayarlar'dan kapatılabilir), bitince
//!   (sonuç gösterisinden sonra) önceki seçime döner; kullanıcı maçta başka bir M seçtiyse dokunulmaz.
//! - Müzik (`crate::muzik`): ses sadece o M seçiliyken dinlenir.
//! - Bilgisayar kullanılırken (fare dahil) 10 sn'de bir AKTIF: klavyenin ışık zaman aşımı ekranla birlikte
//!   işler (sadece RAM).
//!
//! Program açık olduğu sürece çalışır (pencere tepside olsa da). Sadece QMK'lı klavyede. Klavyeye giden:
//! canlı mod paketleri (sadece RAM) ve maç başı / sonu tasarım seçimi (TASARIM_SEC; seçim klavye ayarına
//! 3 sn sonra bir kez yazılır, maç başına iki kayıt).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use pusat_core::canli::Bilgi;

use crate::ayarlar::{self, Kaynak};
#[cfg(feature = "ek-kaynak")]
use crate::ek_kaynak::{self, EkKaynak};
use crate::lol::Lol;
use crate::muzik::Muzik;
use crate::{canli_is, hakem};

/// ~30 kare/sn.
const KARE: Duration = Duration::from_millis(33);
/// Maçtan önceki seçim: program maç ortasında yeniden başlarsa da doğru yere dönülsün.
const ONCEKI_DOSYASI: &str = "lol_onceki.txt";
/// Bundan eski kayıt dikkate alınmaz (program çökmüş, dosya kalmış olabilir).
const ONCEKI_OMRU: u64 = 3 * 3600;
/// Bilgisayar kullanılıyorsa bu aralıkla AKTIF gönderilir.
const AKTIF_ARALIGI: Duration = Duration::from_secs(10);

pub fn baslat(klasor: PathBuf) {
    let _ = std::thread::Builder::new().name("kaynaklar".into()).spawn(move || dongu(&klasor));
}

/// Bilgisayardaki tasarımlar (`tasarimlar.json`); değişince yeniden okunur.
struct Tasarimlar {
    yol: PathBuf,
    zaman: Option<SystemTime>,
    son_bakis: Option<Instant>,
    setler: Vec<Vec<u8>>,
}

impl Tasarimlar {
    fn guncelle(&mut self) {
        if self.son_bakis.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.son_bakis = Some(Instant::now());
        let z = std::fs::metadata(&self.yol).and_then(|m| m.modified()).ok();
        if z != self.zaman {
            self.zaman = z;
            if let Ok(s) = crate::tasarimlari_yukle(&self.yol) {
                self.setler = s;
            }
        }
    }

    fn al(&self, n: u8) -> &[u8] {
        self.setler.get((n as usize).wrapping_sub(1)).map_or(&[], |s| s.as_slice())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gecis {
    Yok,
    /// `hedef`: geçilen (LoL'a bağlı) M.
    Oyunda { onceki: u8, hedef: u8 },
    Bitti,
}

fn dongu(klasor: &Path) {
    let bas = Instant::now();
    let mut tasarimlar =
        Tasarimlar { yol: klasor.join("tasarimlar.json"), zaman: None, son_bakis: None, setler: Vec::new() };
    let mut lol = Lol::yeni();
    let mut muzik = Muzik::yeni();
    #[cfg(feature = "ek-kaynak")]
    let mut ek = EkKaynak::yeni(klasor);
    let mut klavye: Option<Bilgi> = None;
    let mut son_okuma: Option<Instant> = None;
    let mut gecis = Gecis::Yok;
    let mut son_aktif: Option<Instant> = None;
    loop {
        let tur = Instant::now();
        let ayar = ayarlar::al();
        let aralik = if hakem::kaynak_adi().is_some() || lol.oyunda() { 300 } else { 1000 };
        if son_okuma.is_none_or(|t| t.elapsed() >= Duration::from_millis(aralik)) {
            klavye = canli_is::calistir(|c, _| c.merhaba()).ok().filter(|b| b.tasarim_var_mi());
            son_okuma = Some(Instant::now());
        }
        tasarimlar.guncelle();
        lol.guncelle();
        #[cfg(feature = "ek-kaynak")]
        ek.guncelle();
        let hedef = ayar.lol_tasarimi().filter(|_| ayar.lol_otomatik);
        if let Some(b) = klavye
            && oyun_gecisi(&mut gecis, &lol, &b, hedef, klasor)
        {
            son_okuma = None; // seçim değişti: hemen yeniden oku
        }
        if ayar.pc_aktif
            && klavye.is_some()
            && son_aktif.is_none_or(|t| t.elapsed() >= AKTIF_ARALIGI)
            && bosta_ms().is_some_and(|ms| (ms as u128) < AKTIF_ARALIGI.as_millis() + 5000)
        {
            let _ = canli_is::calistir(|c, _| c.aktif());
            son_aktif = Some(Instant::now());
        }
        let secili = klavye.map_or(0, |b| b.secili_tasarim);
        let kaynak = ayar.kaynak(secili);
        muzik.dinle(kaynak == Kaynak::Muzik);
        let t = bas.elapsed().as_secs_f32();
        let taban = tasarimlar.al(secili);
        let kare = match kaynak {
            Kaynak::Lol => lol.kare(taban, t).map(|k| ("LoL", k)),
            #[cfg(feature = "ek-kaynak")]
            Kaynak::Ek => ek.kare(taban, t).map(|k| (ek_kaynak::AD, k)),
            Kaynak::Muzik => muzik.kare(taban, ayar.muzik_stili).map(|k| ("müzik", k)),
            Kaynak::Yok => None,
        };
        let _ = hakem::kaynak(kare);
        std::thread::sleep(KARE.saturating_sub(tur.elapsed()));
    }
}

fn simdi_sn() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn onceki_kaydet(klasor: &Path, n: u8) {
    let _ = std::fs::write(klasor.join(ONCEKI_DOSYASI), format!("{n} {}", simdi_sn()));
}

fn onceki_oku(klasor: &Path) -> Option<u8> {
    let metin = std::fs::read_to_string(klasor.join(ONCEKI_DOSYASI)).ok()?;
    let (n, zaman) = metin.trim().split_once(' ')?;
    let zaman: u64 = zaman.parse().ok()?;
    (simdi_sn().saturating_sub(zaman) < ONCEKI_OMRU).then(|| n.parse().ok()).flatten()
}

/// Bilgisayarda son girişten (fare, klavye, dokunma) bu yana geçen süre.
fn bosta_ms() -> Option<u32> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut son = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `son` geçerli bir LASTINPUTINFO, cbSize doğru; iki çağrı da sadece okur.
    let (tamam, simdi) = unsafe { (GetLastInputInfo(&mut son), GetTickCount()) };
    (tamam != 0).then(|| simdi.wrapping_sub(son.dwTime))
}

/// Maç başında `hedef` M'ye (LoL'a bağlı, otomatik geçiş açık) geçer, sonunda önceki seçime döner.
/// Klavyedeki seçimi değiştirdiyse `true`.
fn oyun_gecisi(g: &mut Gecis, lol: &Lol, b: &Bilgi, hedef: Option<u8>, klasor: &Path) -> bool {
    let sec = |n: u8| canli_is::calistir(move |c, _| c.tasarim_sec(n)).is_ok();
    match *g {
        Gecis::Yok if lol.oyunda() && !lol.bitti() => {
            let Some(hedef) = hedef else { return false };
            if b.secili_tasarim != hedef {
                *g = Gecis::Oyunda { onceki: b.secili_tasarim, hedef };
                onceki_kaydet(klasor, b.secili_tasarim);
                if b.kayitli_mi(hedef) {
                    return sec(hedef);
                }
            } else {
                // Zaten orada: program maç ortasında açıldıysa önceki seçim dosyada.
                *g = Gecis::Oyunda { onceki: onceki_oku(klasor).unwrap_or(hedef), hedef };
            }
        }
        Gecis::Oyunda { onceki, hedef } if !lol.oyunda() || lol.bitti() => {
            *g = if lol.oyunda() { Gecis::Bitti } else { Gecis::Yok };
            let _ = std::fs::remove_file(klasor.join(ONCEKI_DOSYASI));
            if b.secili_tasarim == hedef && onceki != hedef && (onceki == 0 || b.kayitli_mi(onceki)) {
                return sec(onceki);
            }
        }
        Gecis::Bitti if !lol.oyunda() => *g = Gecis::Yok,
        _ => {}
    }
    false
}
