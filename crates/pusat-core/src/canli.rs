//! Yol 2: QMK'daki canlı mod (raw HID, `docs/CANLI_MOD.md`).
//!
//! Canlı mod sadece klavyenin RAM'indeki renk tamponuna yazar, flash'a dokunmaz (aşınma yok). Program
//! kapanır ya da çökerse klavye zaman aşımında kendi efektine döner.
//!
//! Protokol 2'de ayrıca klavyede saklanan 5 tasarım var (M1-M4, MR). [`Canli::tasarim_kaydet`] flash'a
//! yazar; sadece kullanıcı "Klavyeye kaydet" deyince çağrılır. Firmware sadece içeriği değişen sayfaları yazar.
//!
//! **Bootloader komutu (`0x57`) bilerek burada yok.** Arayüz uygulaması bootloader'a geçiremesin diye o
//! komut sadece CLI'daki korumalı `bootloader` komutunda (`crates/pusat-cli/src/bootloader.rs`).

use std::time::{Duration, Instant};

use hidapi::{DeviceInfo, HidApi, HidDevice};

use crate::cihaz::{Izleyici, VID, Yon};
use crate::hata::Hata;

/// QMK firmware'inin PID'i (stok `0x5004`).
pub const PID: u16 = 0x5104;
pub const RAW_SAYFA: u16 = 0xFF60;
pub const RAW_KULLANIM: u16 = 0x61;
/// Raw HID rapor boyu (rapor numarası yok).
pub const RAPOR: usize = 32;
pub const IMZA: u8 = 0x4B;
/// Canlı mod için gereken en düşük protokol.
pub const PROTOKOL: u8 = 1;
/// Klavyede saklanan tasarımlar bu protokolden itibaren var.
pub const PROTOKOL_TASARIM: u8 = 2;
/// Klavyedeki tasarım yeri: M1-M4 ve MR (M5).
pub const TASARIM_SAYISI: u8 = 5;
/// Canlı tampondaki LED sayısı (7 × 20). Numara = satır × 20 + sütun, stokla aynı.
pub const LED_SAYISI: usize = 140;
pub const KARE_BOYU: usize = LED_SAYISI * 3;
/// Bir RENK paketine sığan LED.
pub const PAKET_LED: usize = 9;
pub const MASKE_BOYU: usize = LED_SAYISI.div_ceil(8);

const CEVAP_SURESI_MS: u64 = 500;
/// TASARIM_KAYDET: 7 flash sayfası, sayfa başına silme + yazma ~70 ms (sürüm 6'da ölçüldü: tamamen dolu
/// tasarım 500 ms'yi aşıyor). Klavye bu sürede başka bir şey yapmaz.
const KAYDETME_SURESI_MS: u64 = 3000;

/// Canlı mod komutları. `0x57` (bootloader) bilerek yok.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Komut {
    Merhaba = 0x50,
    CanliAc = 0x51,
    CanliKapat = 0x52,
    Maske = 0x53,
    Renk = 0x54,
    Doldur = 0x55,
    Tut = 0x56,
    // 0x57 bootloader: burada yok (CLI'da).
    /// Protokol 2: canlı tamponu tasarım yerine yazar (**flash**).
    TasarimKaydet = 0x58,
    TasarimOku = 0x59,
    TasarimSec = 0x5A,
    /// Protokol 2: klavyenin kendi efekti (FN tuşlarıyla aynı ayarlar).
    EfektOku = 0x5B,
    /// RAM'de değişir; klavye 3 sn boşta kalınca bir kez flash'a kaydeder (FN tuşları gibi).
    EfektAyarla = 0x5C,
    /// Kullanıcı bilgisayarda etkin (ör. fare): klavyenin ışık zaman aşımı sayacını sıfırlar.
    Aktif = 0x5D,
}

/// Klavyenin kendi efekti ve ışık ayarları.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Efekt {
    /// QMK efekt numarası (1 = düz renk; sıra `docs/CANLI_MOD.md` → Efektler).
    pub efekt: u8,
    pub renk: u8,
    pub doygunluk: u8,
    pub parlaklik: u8,
    pub hiz: u8,
    pub isik_acik: bool,
    /// Yan LED'ler: 0 efekti izler, 1 kapalı, 2 sabit renk.
    pub yan_mod: u8,
    /// Bu kadar dakika tuşa basılmazsa ışıklar söner (0 = hiç).
    pub isik_dk: u8,
}

/// Efekt okumasında ayrıca gelenler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EfektBilgi {
    pub efekt: Efekt,
    pub efekt_sayisi: u8,
    pub en_parlak: u8,
}

/// MERHABA cevabı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bilgi {
    pub protokol: u8,
    pub led_sayisi: u8,
    pub satir: u8,
    pub sutun: u8,
    pub canli_acik: bool,
    /// Protokol 2: tasarım yeri sayısı (1'de 0).
    pub tasarim_sayisi: u8,
    /// Klavyede seçili tasarım (0 = efekt, 1-5).
    pub secili_tasarim: u8,
    /// Kayıtlı tasarımlar: bit 0 = M1 … bit 4 = MR.
    pub kayitli_tasarimlar: u8,
}

impl Bilgi {
    pub fn tasarim_var_mi(&self) -> bool {
        self.protokol >= PROTOKOL_TASARIM && self.tasarim_sayisi >= TASARIM_SAYISI
    }

    pub fn kayitli_mi(&self, n: u8) -> bool {
        (1..=8).contains(&n) && self.kayitli_tasarimlar & (1 << (n - 1)) != 0
    }
}

/// Klavyedeki tasarımlar, 1-5 sırasıyla (420 bayt); kayıtlı değilse `None`.
pub type Tasarimlar = Vec<Option<Vec<u8>>>;

/// Tasarım kaydının sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kayit {
    /// Silinip yazılan flash sayfası (64 bayt; tasarım başına en çok 7). 0 = klavyedeki zaten aynıydı.
    pub sayfa: u8,
    /// Klavyenin kendi karşılaştırması ve bizim geri okumamız ikisi de tuttu mu.
    pub dogrulandi: bool,
}

/// Gönderilecek bir paket (hidapi için başta rapor numarası 0).
pub fn paket(komut: Komut, veri: &[u8]) -> [u8; RAPOR + 1] {
    assert!(veri.len() <= RAPOR - 2, "canlı mod paketine en fazla 30 bayt veri sığar");
    let mut p = [0u8; RAPOR + 1];
    p[1] = komut as u8;
    p[2] = IMZA;
    p[3..3 + veri.len()].copy_from_slice(veri);
    p
}

/// Zaman aşımı (ms) → paketteki değer (× 100 ms, 1-255). 0 klavyede "2 sn" demek, o yüzden en az 1.
pub fn zaman_asimi_degeri(ms: u32) -> u8 {
    (ms / 100).clamp(1, 255) as u8
}

/// LED başına açık / kapalı listesinden maske baytları (LED *i* → bayt *i* / 8, bit *i* % 8).
pub fn maske_baytlari(acik: impl Fn(usize) -> bool) -> [u8; MASKE_BOYU] {
    let mut m = [0u8; MASKE_BOYU];
    for i in (0..LED_SAYISI).filter(|&i| acik(i)) {
        m[i / 8] |= 1 << (i % 8);
    }
    m
}

fn led_farkli(eski: &[u8], yeni: &[u8], i: usize) -> bool {
    eski[i * 3..i * 3 + 3] != yeni[i * 3..i * 3 + 3]
}

/// Değişen LED'leri en az RENK paketiyle kapsayan aralıklar: `(ilk LED, adet)`, adet ≤ 9.
///
/// Soldan ilk değişen LED'den başlayan 9'luk pencereler (sabit boylu aralıklarla nokta örtmede açgözlü
/// seçim en iyisi). Pencerenin sonundaki değişmeyen LED'ler gönderilmez.
pub fn degisen_araliklar(eski: &[u8], yeni: &[u8]) -> Vec<(u8, u8)> {
    assert!(eski.len() >= KARE_BOYU && yeni.len() >= KARE_BOYU);
    let mut sonuc = Vec::new();
    let mut i = 0;
    while i < LED_SAYISI {
        if !led_farkli(eski, yeni, i) {
            i += 1;
            continue;
        }
        let pencere_sonu = (i + PAKET_LED).min(LED_SAYISI);
        let son_degisen = (i..pencere_sonu).rev().find(|&j| led_farkli(eski, yeni, j)).unwrap_or(i);
        sonuc.push((i as u8, (son_degisen + 1 - i) as u8));
        i = pencere_sonu;
    }
    sonuc
}

/// Bütün LED'ler aynı renkse o renk.
pub fn tek_renk(kare: &[u8]) -> Option<[u8; 3]> {
    let ilk = [kare[0], kare[1], kare[2]];
    kare[..KARE_BOYU].as_chunks::<3>().0.iter().all(|c| *c == ilk).then_some(ilk)
}

/// QMK raw HID arayüzü takılı mı? Cihazı açmaz.
pub fn bul(api: &HidApi) -> Option<&DeviceInfo> {
    api.device_list().find(|d| {
        d.vendor_id() == VID && d.product_id() == PID && d.usage_page() == RAW_SAYFA && d.usage() == RAW_KULLANIM
    })
}

pub struct Canli {
    cihaz: HidDevice,
    izleyici: Option<Izleyici>,
}

impl Canli {
    /// Raw HID arayüzünü açar, bekleyen eski cevapları boşaltır. Klavyeye bir şey göndermez.
    pub fn ac(api: &HidApi) -> Result<Self, Hata> {
        let cihaz = bul(api).ok_or(Hata::QmkBulunamadi)?.open_device(api)?;
        let c = Canli { cihaz, izleyici: None };
        let mut t = [0u8; RAPOR];
        for _ in 0..64 {
            if c.cihaz.read_timeout(&mut t, 0)? == 0 {
                break;
            }
        }
        Ok(c)
    }

    pub fn izle(&mut self, izleyici: Izleyici) {
        self.izleyici = Some(izleyici);
    }

    fn kaydet(&self, yon: Yon, p: &[u8]) {
        if let Some(f) = &self.izleyici {
            f(yon, p);
        }
    }

    /// Paketi gönderir, aynı komutla dönen cevabı bekler (akış kontrolü), durumu denetler.
    fn gonder(&self, komut: Komut, veri: &[u8]) -> Result<[u8; RAPOR], Hata> {
        let p = paket(komut, veri);
        self.kaydet(Yon::Giden, &p[1..]);
        let n = self.cihaz.write(&p)?;
        if n < RAPOR {
            return Err(Hata::EksikYazma(n));
        }
        let sure = if komut == Komut::TasarimKaydet { KAYDETME_SURESI_MS } else { CEVAP_SURESI_MS };
        let son = Instant::now() + Duration::from_millis(sure);
        let mut cevap = [0u8; RAPOR];
        loop {
            let kalan = son.saturating_duration_since(Instant::now());
            if kalan.is_zero() {
                return Err(Hata::ZamanAsimi { komut: komut as u8, ms: sure as i32 });
            }
            let n = self.cihaz.read_timeout(&mut cevap, kalan.as_millis().max(1) as i32)?;
            if n >= 2 && cevap[0] == komut as u8 {
                self.kaydet(Yon::Gelen, &cevap[..n]);
                if cevap[1] != 0 {
                    return Err(Hata::CihazHatasi { komut: komut as u8, kod: cevap[1] });
                }
                return Ok(cevap);
            }
            if n > 0 {
                self.kaydet(Yon::Atlanan, &cevap[..n]);
            }
        }
    }

    pub fn merhaba(&self) -> Result<Bilgi, Hata> {
        let v = self.gonder(Komut::Merhaba, &[])?;
        // Protokol 1 [7..] baytlarını değiştirmiyor: gönderdiğimiz sıfırlar geri gelir.
        Ok(Bilgi {
            protokol: v[2],
            led_sayisi: v[3],
            satir: v[4],
            sutun: v[5],
            canli_acik: v[6] != 0,
            tasarim_sayisi: v[7],
            secili_tasarim: v[8],
            kayitli_tasarimlar: v[9],
        })
    }

    /// MERHABA ile bu programın bildiği protokol mü diye bakar (1 ve üstü; 2 tasarımları ekler).
    pub fn uyumlu_mu(&self) -> Result<Bilgi, Hata> {
        let b = self.merhaba()?;
        if b.protokol < PROTOKOL || usize::from(b.led_sayisi) != LED_SAYISI {
            return Err(Hata::UyumsuzCanliMod { protokol: b.protokol, led: b.led_sayisi });
        }
        Ok(b)
    }

    /// Canlı modu açar. Kapalıyken açılırsa klavye maskeyi "hepsi" yapar.
    pub fn canli_ac(&self, zaman_asimi_ms: u32) -> Result<(), Hata> {
        self.gonder(Komut::CanliAc, &[zaman_asimi_degeri(zaman_asimi_ms)]).map(drop)
    }

    /// Klavye hemen kendi efektine döner.
    pub fn kapat(&self) -> Result<(), Hata> {
        self.gonder(Komut::CanliKapat, &[]).map(drop)
    }

    pub fn maske(&self, m: &[u8; MASKE_BOYU]) -> Result<(), Hata> {
        self.gonder(Komut::Maske, m).map(drop)
    }

    /// `ilk` LED'den başlayarak en fazla 9 LED'in rengi (R G B × adet).
    pub fn renk(&self, ilk: u8, renkler: &[u8]) -> Result<(), Hata> {
        let adet = renkler.len() / 3;
        assert!(renkler.len().is_multiple_of(3) && (1..=PAKET_LED).contains(&adet), "RENK paketi 1-9 LED");
        assert!(usize::from(ilk) + adet <= LED_SAYISI, "LED numarası 140'ı aşıyor");
        let mut v = Vec::with_capacity(2 + renkler.len());
        v.push(ilk);
        v.push(adet as u8);
        v.extend_from_slice(renkler);
        self.gonder(Komut::Renk, &v).map(drop)
    }

    pub fn doldur(&self, rgb: [u8; 3]) -> Result<(), Hata> {
        self.gonder(Komut::Doldur, &rgb).map(drop)
    }

    /// Sadece zaman aşımını yeniler.
    pub fn tut(&self) -> Result<(), Hata> {
        self.gonder(Komut::Tut, &[]).map(drop)
    }

    /// Klavyedeki tampon `eski`yken `yeni`yi gösterir: sadece değişen LED'ler gider. Gönderilen paket
    /// sayısını döndürür (0 = değişen yok, hiçbir şey gönderilmedi). Kareler en az 420 bayt (140 × RGB).
    pub fn kare(&self, eski: &[u8], yeni: &[u8]) -> Result<usize, Hata> {
        let araliklar = degisen_araliklar(eski, yeni);
        if araliklar.len() > 1
            && let Some(rgb) = tek_renk(yeni)
        {
            self.doldur(rgb)?;
            return Ok(1);
        }
        for &(ilk, adet) in &araliklar {
            let a = usize::from(ilk) * 3;
            self.renk(ilk, &yeni[a..a + usize::from(adet) * 3])?;
        }
        Ok(araliklar.len())
    }

    /// Bütün kareyi gönderir (klavyedeki tamponu bilmeden).
    pub fn tam_kare(&self, yeni: &[u8]) -> Result<usize, Hata> {
        if let Some(rgb) = tek_renk(yeni) {
            self.doldur(rgb)?;
            return Ok(1);
        }
        // Siyah tampondan fark: önce siyaha doldur, sonra sadece yanan LED'leri gönder.
        self.doldur([0, 0, 0])?;
        Ok(1 + self.kare(&[0u8; KARE_BOYU], yeni)?)
    }

    /// Canlı modu açar, bütün LED'leri canlı yapar ve kareyi gösterir.
    pub fn baslat(&self, zaman_asimi_ms: u32, kare: &[u8]) -> Result<(), Hata> {
        self.canli_ac(zaman_asimi_ms)?;
        self.maske(&[0xFF; MASKE_BOYU])?;
        self.tam_kare(kare).map(drop)
    }

    fn tasarim_destekli(&self) -> Result<Bilgi, Hata> {
        let b = self.merhaba()?;
        if !b.tasarim_var_mi() {
            return Err(Hata::TasarimDesteklenmiyor(b.protokol));
        }
        Ok(b)
    }

    /// `n`. tasarımı (1-5) okur: 420 bayt. Kayıtlı olmayan yerin içeriği anlamsızdır (bkz. [`Bilgi::kayitli_mi`]).
    pub fn tasarim_oku(&self, n: u8) -> Result<Vec<u8>, Hata> {
        assert!((1..=TASARIM_SAYISI).contains(&n), "tasarım 1-5");
        let mut v = Vec::with_capacity(KARE_BOYU);
        for ilk in (0..LED_SAYISI).step_by(PAKET_LED) {
            let adet = PAKET_LED.min(LED_SAYISI - ilk);
            let c = self.gonder(Komut::TasarimOku, &[n, ilk as u8, adet as u8])?;
            v.extend_from_slice(&c[5..5 + adet * 3]);
        }
        Ok(v)
    }

    /// Kayıtlı tasarımlar (1-5 sırasıyla; kayıtlı değilse `None`) ve MERHABA bilgisi.
    pub fn tasarimlari_oku(&self) -> Result<(Bilgi, Tasarimlar), Hata> {
        let b = self.tasarim_destekli()?;
        let t = (1..=TASARIM_SAYISI)
            .map(|n| if b.kayitli_mi(n) { self.tasarim_oku(n).map(Some) } else { Ok(None) })
            .collect::<Result<_, _>>()?;
        Ok((b, t))
    }

    /// **Flash'a yazar.** `kare`yi canlı tampona yükler (klavyedeki tampon `bilinen` ise sadece farkı) ve
    /// `n`. tasarım yerine (1-5) kaydeder. Sonra geri okuyup karşılaştırır.
    pub fn tasarim_kaydet(&self, n: u8, kare: &[u8], bilinen: Option<&[u8]>) -> Result<Kayit, Hata> {
        assert!((1..=TASARIM_SAYISI).contains(&n), "tasarım 1-5");
        self.tasarim_destekli()?;
        match bilinen {
            Some(b) => self.kare(b, kare)?,
            None => self.tam_kare(kare)?,
        };
        let c = self.gonder(Komut::TasarimKaydet, &[n])?;
        let geri = self.tasarim_oku(n)?;
        let kayitli = self.merhaba()?.kayitli_mi(n);
        Ok(Kayit { sayfa: c[3], dogrulandi: c[4] == 1 && kayitli && geri[..] == kare[..KARE_BOYU] })
    }

    pub fn efekt_oku(&self) -> Result<EfektBilgi, Hata> {
        self.tasarim_destekli()?;
        let v = self.gonder(Komut::EfektOku, &[])?;
        Ok(EfektBilgi {
            efekt: Efekt {
                efekt: v[2],
                renk: v[3],
                doygunluk: v[4],
                parlaklik: v[5],
                hiz: v[6],
                isik_acik: v[7] != 0,
                yan_mod: v[10],
                isik_dk: v[11],
            },
            efekt_sayisi: v[8],
            en_parlak: v[9],
        })
    }

    /// Efekti ve ışık ayarlarını değiştirir. `tasarimi_kapat`: klavyede seçili tasarım varsa kapatılır
    /// (efekt görünsün). Klavye ayarları 3 sn boşta kalınca bir kez flash'a kaydeder.
    pub fn efekt_ayarla(&self, e: &Efekt, tasarimi_kapat: bool) -> Result<(), Hata> {
        self.tasarim_destekli()?;
        let veri = [
            e.efekt,
            e.renk,
            e.doygunluk,
            e.parlaklik,
            e.hiz,
            e.isik_acik as u8,
            e.yan_mod,
            tasarimi_kapat as u8,
            e.isik_dk,
        ];
        self.gonder(Komut::EfektAyarla, &veri).map(drop)
    }

    /// Kullanıcı bilgisayarda etkin: ışık zaman aşımı sayacını sıfırlar (sadece RAM).
    pub fn aktif(&self) -> Result<(), Hata> {
        self.gonder(Komut::Aktif, &[]).map(drop)
    }

    /// Klavyede gösterilecek tasarımı seçer (0 = efekt). Seçim klavyenin ayarlarına kaydedilir.
    pub fn tasarim_sec(&self, n: u8) -> Result<(), Hata> {
        assert!(n <= TASARIM_SAYISI, "tasarım 0-5");
        self.tasarim_destekli()?;
        self.gonder(Komut::TasarimSec, &[n]).map(drop)
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn kare_ile(degisen: &[(usize, [u8; 3])]) -> Vec<u8> {
        let mut k = vec![0u8; KARE_BOYU];
        for &(i, c) in degisen {
            k[i * 3..i * 3 + 3].copy_from_slice(&c);
        }
        k
    }

    #[test]
    fn paket_bicimi() {
        let p = paket(Komut::Renk, &[126, 1, 0xFF, 0, 0]);
        assert_eq!(p.len(), 33);
        assert_eq!(p[..8], [0, 0x54, 0x4B, 126, 1, 0xFF, 0, 0]);
    }

    #[test]
    fn bootloader_komutu_yok() {
        // Arayüz uygulaması bu modülü kullanıyor: hiçbir komut 0x57 (bootloader) olmamalı.
        let hepsi = [
            Komut::Merhaba,
            Komut::CanliAc,
            Komut::CanliKapat,
            Komut::Maske,
            Komut::Renk,
            Komut::Doldur,
            Komut::Tut,
            Komut::TasarimKaydet,
            Komut::TasarimOku,
            Komut::TasarimSec,
            Komut::EfektOku,
            Komut::EfektAyarla,
            Komut::Aktif,
        ];
        for k in hepsi {
            assert!((0x50..=0x5D).contains(&(k as u8)) && k as u8 != 0x57, "{k:?}");
        }
    }

    #[test]
    fn kayitli_tasarim_bitleri() {
        let b = Bilgi {
            protokol: 2,
            led_sayisi: 140,
            satir: 7,
            sutun: 20,
            canli_acik: false,
            tasarim_sayisi: 5,
            secili_tasarim: 0,
            kayitli_tasarimlar: 0b1_0010,
        };
        assert!(b.tasarim_var_mi());
        assert!(!b.kayitli_mi(1) && b.kayitli_mi(2) && b.kayitli_mi(5) && !b.kayitli_mi(0));
        let eski = Bilgi { protokol: 1, tasarim_sayisi: 0, ..b };
        assert!(!eski.tasarim_var_mi());
    }

    #[test]
    fn zaman_asimi() {
        assert_eq!(zaman_asimi_degeri(3000), 30);
        assert_eq!(zaman_asimi_degeri(0), 1);
        assert_eq!(zaman_asimi_degeri(99_999), 255);
    }

    #[test]
    fn maske() {
        let m = maske_baytlari(|i| i == 0 || i == 9 || i == 139);
        assert_eq!(m.len(), 18);
        assert_eq!(m[0], 0b1);
        assert_eq!(m[1], 0b10);
        assert_eq!(m[17], 0b1000);
        assert_eq!(maske_baytlari(|_| true)[17], 0x0F);
    }

    #[test]
    fn araliklar() {
        let bos = vec![0u8; KARE_BOYU];
        assert!(degisen_araliklar(&bos, &bos).is_empty());
        // Tek LED.
        assert_eq!(degisen_araliklar(&bos, &kare_ile(&[(126, [1, 0, 0])])), [(126, 1)]);
        // 9'luk pencereye sığan iki LED tek pakette, aradaki değişmeyen de gider.
        assert_eq!(degisen_araliklar(&bos, &kare_ile(&[(10, [1, 1, 1]), (18, [1, 1, 1])])), [(10, 9)]);
        // Pencereyi bir aşınca iki paket.
        assert_eq!(degisen_araliklar(&bos, &kare_ile(&[(10, [1, 1, 1]), (19, [1, 1, 1])])), [(10, 1), (19, 1)]);
        // Son LED: pencere 140'ı aşmaz.
        assert_eq!(degisen_araliklar(&bos, &kare_ile(&[(135, [1, 1, 1]), (139, [1, 1, 1])])), [(135, 5)]);
        // Hepsi değişirse 16 paket (140 / 9).
        let dolu = vec![7u8; KARE_BOYU];
        let a = degisen_araliklar(&bos, &dolu);
        assert_eq!(a.len(), 16);
        assert_eq!(a.iter().map(|&(_, n)| usize::from(n)).sum::<usize>(), LED_SAYISI);
        assert_eq!(*a.last().unwrap(), (135, 5));
    }

    #[test]
    fn uzun_kare_kabul() {
        // Arayüz stoktaki 144 LED'lik (432 bayt) tamponu gönderebilir; 140'tan sonrası yok sayılır.
        let eski = vec![0u8; 432];
        let mut yeni = vec![0u8; 432];
        yeni[431] = 9;
        assert!(degisen_araliklar(&eski, &yeni).is_empty());
    }

    #[test]
    fn tek_renk_bulma() {
        assert_eq!(tek_renk(&vec![0u8; KARE_BOYU]), Some([0, 0, 0]));
        assert_eq!(tek_renk(&kare_ile(&[(5, [1, 0, 0])])), None);
        let mut k = [10u8, 20, 30].repeat(LED_SAYISI);
        k.extend_from_slice(&[1, 2, 3, 4, 5, 6]); // 432'ye uzatılmış: fazlası sayılmaz
        assert_eq!(tek_renk(&k), Some([10, 20, 30]));
    }
}
