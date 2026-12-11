//! Klavyeyi bulma, açma ve istek/cevap alışverişi.
//!
//! Okuma: `0x03`, `0x05`, `0x10`. Yazma: sadece `0x11` ile M1-M4 renk setleri. `0x06` (ayar / tuş tablosu)
//! bilerek yok; yeni bir komut ya da yazma aralığı ancak klavyede denenip doğrulandıktan sonra eklenir (bkz.
//! `docs/GUVENLIK.md`).

use std::time::{Duration, Instant};

use hidapi::{DeviceInfo, HidApi, HidDevice};

use crate::hata::Hata;
use crate::led;
use crate::paket::{self, Komut, PAKET_BOYU};

pub const VID: u16 = 0x0C45;
pub const PID: u16 = 0x5004;
/// Ayar kanalı: arayüz 1'deki üreticiye özel koleksiyon.
pub const ARAYUZ: i32 = 1;
pub const KULLANIM_SAYFASI: u16 = 0xFF1C;

/// Bir paketin cevabı için beklenen en uzun süre.
const CEVAP_SURESI_MS: i32 = 1000;

/// Paket akışını izlemek için (ham kayıt).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Yon {
    Giden,
    Gelen,
    /// Beklenen cevap olmayan gelen paket (ör. M1 olayı).
    Atlanan,
}

pub type Izleyici = Box<dyn Fn(Yon, &[u8])>;

/// Klavyenin HID koleksiyonlarından biri (bilgi amaçlı listeleme için).
#[derive(Debug, Clone)]
pub struct Koleksiyon {
    pub arayuz: i32,
    pub kullanim_sayfasi: u16,
    pub kullanim: u16,
    pub yol: String,
    pub urun: Option<String>,
}

/// `0C45:5004`'ün bütün HID koleksiyonlarını listeler. Cihazı açmaz, hiçbir şey göndermez.
pub fn koleksiyonlari_listele(api: &HidApi) -> Vec<Koleksiyon> {
    api.device_list()
        .filter(|d| d.vendor_id() == VID && d.product_id() == PID)
        .map(|d| Koleksiyon {
            arayuz: d.interface_number(),
            kullanim_sayfasi: d.usage_page(),
            kullanim: d.usage(),
            yol: d.path().to_string_lossy().into_owned(),
            urun: d.product_string().map(str::to_owned),
        })
        .collect()
}

fn ayar_kanali_mi(d: &DeviceInfo) -> bool {
    d.vendor_id() == VID && d.product_id() == PID && d.interface_number() == ARAYUZ && d.usage_page() == KULLANIM_SAYFASI
}

pub struct Klavye {
    cihaz: HidDevice,
    izleyici: Option<Izleyici>,
}

impl Klavye {
    /// Ayar kanalını açar ve bekleyen eski paketleri boşaltır. Klavyeye hiçbir şey göndermez.
    pub fn ac(api: &HidApi) -> Result<Self, Hata> {
        let bilgi = api.device_list().find(|d| ayar_kanali_mi(d)).ok_or(Hata::Bulunamadi)?;
        let cihaz = bilgi.open_device(api)?;
        let k = Klavye { cihaz, izleyici: None };
        k.bekleyenleri_bosalt()?;
        Ok(k)
    }

    pub fn izle(&mut self, izleyici: Izleyici) {
        self.izleyici = Some(izleyici);
    }

    fn kaydet(&self, yon: Yon, paket: &[u8]) {
        if let Some(f) = &self.izleyici {
            f(yon, paket);
        }
    }

    fn bekleyenleri_bosalt(&self) -> Result<(), Hata> {
        let mut tampon = [0u8; PAKET_BOYU + 1];
        for _ in 0..64 {
            let n = self.cihaz.read_timeout(&mut tampon, 0)?;
            if n == 0 {
                break;
            }
            self.kaydet(Yon::Atlanan, &tampon[..n]);
        }
        Ok(())
    }

    /// Bir paket gönderir, yankısını bekler ve veri kısmını döndürür.
    fn sorgu(&self, komut: Komut, adres: u16, uzunluk: u8, veri: &[u8]) -> Result<Vec<u8>, Hata> {
        let istek = paket::istek(komut, adres, uzunluk, veri)?;
        self.kaydet(Yon::Giden, &istek);
        let yazilan = self.cihaz.write(&istek)?;
        if yazilan < PAKET_BOYU {
            return Err(Hata::EksikYazma(yazilan));
        }

        let son = Instant::now() + Duration::from_millis(CEVAP_SURESI_MS as u64);
        let mut tampon = [0u8; PAKET_BOYU + 1];
        loop {
            let kalan = son.saturating_duration_since(Instant::now());
            if kalan.is_zero() {
                return Err(Hata::ZamanAsimi { komut: komut as u8, ms: CEVAP_SURESI_MS });
            }
            let n = self.cihaz.read_timeout(&mut tampon, kalan.as_millis().max(1) as i32)?;
            if n == 0 {
                continue;
            }
            let gelen = &tampon[..n];
            if paket::cevap_mi(&istek, gelen) {
                self.kaydet(Yon::Gelen, gelen);
                return paket::cevabi_coz(&istek, gelen).map(<[u8]>::to_vec);
            }
            self.kaydet(Yon::Atlanan, gelen);
        }
    }

    /// `0x01 … 0x02` ile sarılmış işlem (orijinal programın yaptığı gibi).
    ///
    /// `0x02` sırasında klavye ayarlarını flash'a kaydediyor olabilir. Okumada değişen bir şey olmadığı
    /// için bu, aynı ayarları yeniden kaydetmek demek.
    pub fn sarili<T>(&self, islem: impl FnOnce(&Self) -> Result<T, Hata>) -> Result<T, Hata> {
        self.baslat()?;
        let sonuc = islem(self);
        let bitir = self.bitir();
        let deger = sonuc?;
        bitir?;
        Ok(deger)
    }

    /// `0x01` tek başına. Deney için; normalde [`Klavye::sarili`] kullanılır.
    pub fn baslat(&self) -> Result<(), Hata> {
        self.sorgu(Komut::Baslat, 0, 0, &[]).map(drop)
    }

    /// `0x02` tek başına. Kalıcı kaydı bunun yaptığı düşünülüyor (test ediliyor).
    pub fn bitir(&self) -> Result<(), Hata> {
        self.sorgu(Komut::Bitir, 0, 0, &[]).map(drop)
    }

    /// `0x03`: yetenekler (orijinal program 0x2c bayt istiyor).
    pub fn yetenekleri_oku(&self) -> Result<Vec<u8>, Hata> {
        self.sorgu(Komut::YetenekOku, 0, 0x2c, &[])
    }

    /// `0x05`: ayar alanından tek paketle okur (en fazla 56 bayt).
    pub fn ayar_oku(&self, adres: u16, uzunluk: u8) -> Result<Vec<u8>, Hata> {
        self.sorgu(Komut::AyarOku, adres, uzunluk, &[])
    }

    /// `0x10`: özel renk tamponundan `toplam` bayt okur.
    pub fn renk_oku(&self, adres: u16, toplam: usize) -> Result<Vec<u8>, Hata> {
        let (veri, hata) = self.alan_oku(Alan::Renk, adres, toplam);
        match hata {
            Some(e) => Err(e),
            None => Ok(veri),
        }
    }

    /// `0x11`: M1-M4 renk setlerine yazar (54 baytlık parçalarla).
    ///
    /// Sadece setlerin 432 baytlık kısmına ve LED sınırına hizalı yazar; başka her şey reddedilir.
    /// `0x01 … 0x02` ile sarmaz: orijinal program gibi [`Klavye::sarili`] içinde çağrılmalı.
    pub fn renk_yaz(&self, adres: u16, veri: &[u8]) -> Result<(), Hata> {
        renk_yazma_denetle(adres, veri.len())?;
        let mut adr = adres;
        for parca in veri.chunks(0x36) {
            self.sorgu(Komut::RenkYaz, adr, parca.len() as u8, parca)?;
            adr += parca.len() as u16;
        }
        Ok(())
    }

    /// Bir alanı parça parça okur. Hata olursa o ana kadar okunanı ve hatayı birlikte döndürür.
    pub fn alan_oku(&self, alan: Alan, adres: u16, toplam: usize) -> (Vec<u8>, Option<Hata>) {
        let (komut, parca) = match alan {
            Alan::Ayar => (Komut::AyarOku, 0x38usize),
            Alan::Renk => (Komut::RenkOku, 0x36usize),
        };
        let mut sonuc = Vec::with_capacity(toplam);
        let mut adr = adres;
        while sonuc.len() < toplam {
            let istenen = parca.min(toplam - sonuc.len());
            match self.sorgu(komut, adr, istenen as u8, &[]) {
                Ok(v) if v.is_empty() => {
                    return (sonuc, Some(Hata::BozukCevap("klavye boş veri döndürdü")));
                }
                Ok(v) => {
                    let alinan = v.len().min(istenen);
                    sonuc.extend_from_slice(&v[..alinan]);
                    adr = adr.wrapping_add(alinan as u16);
                }
                Err(e) => return (sonuc, Some(e)),
            }
        }
        (sonuc, None)
    }
}

/// Orijinal programın exe adı.
pub const ORIJINAL_PROGRAM: &str = "PUSAT K3 Mechanical Keyboard.exe";

/// Orijinal program çalışıyor mu? İkisi aynı anda klavyeyle konuşmamalı.
///
/// `tasklist` konsol penceresi açmadan çalıştırılır (arayüzden çağrıldığında siyah pencere çıkmasın).
pub fn orijinal_program_acik() -> bool {
    let mut komut = std::process::Command::new("tasklist");
    komut.args(["/FI", &format!("IMAGENAME eq {ORIJINAL_PROGRAM}"), "/NH", "/FO", "CSV"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        komut.creation_flags(CREATE_NO_WINDOW);
    }
    komut
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(ORIJINAL_PROGRAM))
        .unwrap_or(false)
}

/// `0x11` yazmasının izinli olup olmadığını denetler (klavyeye hiçbir şey göndermez).
pub fn renk_yazma_denetle(adres: u16, uzunluk: usize) -> Result<(), Hata> {
    if adres >= 4 * led::SET_ARALIGI {
        return Err(Hata::YasakYazma("renk setleri 0x000-0x7ff arasında"));
    }
    let set_ici = usize::from(adres % led::SET_ARALIGI);
    if uzunluk == 0 || !uzunluk.is_multiple_of(3) || !set_ici.is_multiple_of(3) {
        return Err(Hata::YasakYazma("LED sınırına (3 bayt) hizalı değil"));
    }
    if set_ici + uzunluk > led::TAMPON_BOYU {
        return Err(Hata::YasakYazma("setin 432 baytlık kısmını aşıyor"));
    }
    Ok(())
}

/// Okunabilen alanlar. Sadece okuma komutlarına karşılık gelir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alan {
    /// `0x05`: efekt ayarları ve tuş atama tablosu.
    Ayar,
    /// `0x10`: M1-M4 tuş başına renk setleri.
    Renk,
}

#[cfg(test)]
mod testler {
    use super::renk_yazma_denetle as d;

    #[test]
    fn izinli_yazmalar() {
        assert!(d(0x200, 3).is_ok()); // M2 Esc
        assert!(d(0x000, 432).is_ok()); // M1 tamamı
        assert!(d(0x600 + 429, 3).is_ok()); // M4 son LED
    }

    #[test]
    fn yasak_yazmalar() {
        assert!(d(0x800, 3).is_err()); // setlerin dışı
        assert!(d(0x201, 3).is_err()); // LED sınırı değil
        assert!(d(0x200, 4).is_err()); // 3'ün katı değil
        assert!(d(0x200, 0).is_err()); // boş
        assert!(d(0x200 + 432, 3).is_err()); // setin boş 80 baytı
        assert!(d(0x200 + 429, 6).is_err()); // setin sonunu aşıyor
        assert!(d(0xffff, 3).is_err());
    }
}
