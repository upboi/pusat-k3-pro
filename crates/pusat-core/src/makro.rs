//! Makro biçimleri. Firmware'den çözüldü (Ghidra); bkz. `docs/PROTOKOL.md` → Makro biçimleri.
//!
//! Bu modül sadece kodlar ve çözer, klavyeye hiçbir şey göndermez. USB'den makro okuma (`0x09`) ve
//! yazma (`0x0A`) henüz denenmedi. ❓ işaretli ayrıntılar ilk testte doğrulanacak.
//!
//! İki tür makro var:
//! - **Yazılım makrosu:** bilgisayardan yazılır, flash `0xAF00` deposunda durur. Bir tuşun kaydı
//!   `05 01 NN` olunca makro *NN* çalar (firmware `0x4A2C`).
//! - **Rec makrosu:** klavyede REC ile kaydedilir, `0xCB00`'da 64 baytlık yuvalarda durur. G tuşunun
//!   kaydı `05 1A 0N` olur.

/// Yazılım makrosu deposunun boyu: flash `0xAF00`-`0xCAFF`. `0x09` / `0x0A` adresi bu depo içindeki konum.
pub const DEPO_BOYU: usize = 0x1C00;
/// Konum tablosunun depodaki yeri. Makro *NN*'nin konumu (16 bit, küçük uçlu) `0x10 + 2 × NN`'de.
pub const TABLO: usize = 0x10;
/// Fabrika ayarına dönüş depo başından 0x80 bayt siliyor. Tablo en çok (0x80 − 0x10) / 2 makro
/// alıyor olmalı ❓. Makro verisi bu yüzden 0x80'den başlatılır.
pub const EN_COK_MAKRO: usize = (VERI_BASI - TABLO) / 2;
pub const VERI_BASI: usize = 0x80;
/// Olayın bekleme alanı 12 bit.
pub const EN_UZUN_BEKLEME: u16 = 0x0FFF;
/// Bekleme birimi (hesap, ❓): SysTick 0,3 ms; sayaç 33 adımda bir azalıyor → ~9,9 ms.
pub const BEKLEME_BIRIMI_MS: f64 = 9.9;
/// Rec makrosu yuvası (bayt).
pub const REC_YUVASI: usize = 0x40;

/// Makrodaki bir tuş.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MakroTus {
    /// HID klavye kullanım kodu.
    Normal(u8),
    /// Değiştirici bit maskesi (01 LCtrl, 02 LShift, 04 LAlt, 08 LWin, 10 RCtrl, 20 RShift, 40 RAlt, 80 RWin).
    Degistirici(u8),
}

/// Bir makro olayı: tuşa bas ya da bırak, sonra `bekleme` kadar bekle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Olay {
    pub tus: MakroTus,
    pub bas: bool,
    /// Bu olaydan sonraki bekleme, firmware birimiyle (~10 ms ❓). En çok `EN_UZUN_BEKLEME`.
    pub bekleme: u16,
}

/// Olay türü (bayt 1'in 4-6. bitleri). Firmware sadece 2'yi (klavye) çalıyor.
const TUR_KLAVYE: u8 = 2;

impl Olay {
    /// 4 bayt: bekleme alt 8 bit | bas (bit 7) + tür (bit 4-6) + bekleme üst 4 bit | alt tür | kod.
    pub fn kodla(&self) -> [u8; 4] {
        let b = self.bekleme.min(EN_UZUN_BEKLEME);
        // Alt tür: 1 değiştirici, 2 normal tuş. Firmware sadece 1'e bakıyor; 2, tuş tablosundaki
        // `02 01` / `02 02` ile aynı olsun diye.
        let (alt, kod) = match self.tus {
            MakroTus::Degistirici(m) => (1, m),
            MakroTus::Normal(k) => (2, k),
        };
        [(b & 0xff) as u8, (u8::from(self.bas) << 7) | (TUR_KLAVYE << 4) | (b >> 8) as u8, alt, kod]
    }

    /// Firmware'in çalmadığı türler (klavye dışı) `None`.
    pub fn coz(b: [u8; 4]) -> Option<Olay> {
        if (b[1] >> 4) & 7 != TUR_KLAVYE {
            return None;
        }
        Some(Olay {
            tus: if b[2] == 1 { MakroTus::Degistirici(b[3]) } else { MakroTus::Normal(b[3]) },
            bas: b[1] & 0x80 != 0,
            bekleme: u16::from(b[0]) | (u16::from(b[1] & 0x0f) << 8),
        })
    }
}

/// Bir yazılım makrosu.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Makro {
    /// Kaç kez çalınacağı (firmware 0 ve 1'i bir kez sayıyor).
    pub tekrar: u8,
    pub olaylar: Vec<Olay>,
}

impl Makro {
    /// Depodaki boyu: 4 baytlık baş + olay başına 4 bayt.
    pub fn boy(&self) -> usize {
        4 + 4 * self.olaylar.len()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum MakroHatasi {
    CokFazlaMakro(usize),
    DepoyaSigmiyor(usize),
    CokFazlaOlay(usize),
}

impl std::fmt::Display for MakroHatasi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MakroHatasi::CokFazlaMakro(n) => write!(f, "en çok {EN_COK_MAKRO} makro olabilir, istenen {n}"),
            MakroHatasi::DepoyaSigmiyor(n) => {
                write!(f, "makrolar depoya sığmıyor: {n} bayt, yer {} bayt", DEPO_BOYU - VERI_BASI)
            }
            MakroHatasi::CokFazlaOlay(n) => write!(f, "bir makroda en çok 65535 olay olabilir, istenen {n}"),
        }
    }
}

impl std::error::Error for MakroHatasi {}

/// Makroların depo görüntüsü (`0x0A` ile depo adresi 0'dan yazılacak hali). Makro *NN* = `makrolar[NN]`.
///
/// Düzen: 0x00-0x0F boş (❓ firmware okumuyor), 0x10'dan konum tablosu, 0x80'den makrolar arka arkaya.
/// Sadece kullanılan kısım döner; deponun geri kalanına dokunulmaz.
pub fn depo_kodla(makrolar: &[Makro]) -> Result<Vec<u8>, MakroHatasi> {
    if makrolar.len() > EN_COK_MAKRO {
        return Err(MakroHatasi::CokFazlaMakro(makrolar.len()));
    }
    let toplam = VERI_BASI + makrolar.iter().map(Makro::boy).sum::<usize>();
    if toplam > DEPO_BOYU {
        return Err(MakroHatasi::DepoyaSigmiyor(toplam - VERI_BASI));
    }
    let mut depo = vec![0u8; VERI_BASI];
    for (nn, m) in makrolar.iter().enumerate() {
        let sayi = u16::try_from(m.olaylar.len()).map_err(|_| MakroHatasi::CokFazlaOlay(m.olaylar.len()))?;
        let konum = depo.len() as u16; // toplam <= DEPO_BOYU < 0x10000
        depo[TABLO + 2 * nn..TABLO + 2 * nn + 2].copy_from_slice(&konum.to_le_bytes());
        depo.extend_from_slice(&sayi.to_le_bytes());
        depo.extend_from_slice(&[m.tekrar, 0]);
        for o in &m.olaylar {
            depo.extend_from_slice(&o.kodla());
        }
    }
    Ok(depo)
}

/// Depo görüntüsünden makro *NN*'yi okur. Konumu 0 ya da depo dışı olan makro yok sayılır.
/// Klavye dışı olaylar (firmware'in de çalmadığı) atlanır.
pub fn depo_makrosu(depo: &[u8], nn: usize) -> Option<Makro> {
    let t = TABLO + 2 * nn;
    let konum = usize::from(u16::from_le_bytes([*depo.get(t)?, *depo.get(t + 1)?]));
    if konum == 0 || konum + 4 > depo.len() {
        return None;
    }
    let sayi = usize::from(u16::from_le_bytes([depo[konum], depo[konum + 1]]));
    let olaylar = (0..sayi)
        .map_while(|i| depo.get(konum + 4 + 4 * i..konum + 8 + 4 * i))
        .filter_map(|b| Olay::coz([b[0], b[1], b[2], b[3]]))
        .collect();
    Some(Makro { tekrar: depo[konum + 2], olaylar })
}

/// Rec makrosu yuvasını (64 bayt) olaylara çevirir. Bekleme kaydedilmiyor; hepsi 0.
/// Biçim: HID kodu (bas + bırak), `FF m` (değiştirici bas), `FE m` (değiştirici bırak); `< 4` son.
pub fn rec_coz(yuva: &[u8]) -> Vec<Olay> {
    let mut olaylar = Vec::new();
    let mut i = 0;
    while let Some(&b) = yuva.get(i) {
        match b {
            0..=3 => break,
            0xff | 0xfe => {
                let Some(&m) = yuva.get(i + 1) else { break };
                olaylar.push(Olay { tus: MakroTus::Degistirici(m), bas: b == 0xff, bekleme: 0 });
                i += 2;
            }
            k => {
                olaylar.push(Olay { tus: MakroTus::Normal(k), bas: true, bekleme: 0 });
                olaylar.push(Olay { tus: MakroTus::Normal(k), bas: false, bekleme: 0 });
                i += 1;
            }
        }
    }
    olaylar
}

/// Milisaniyeyi firmware bekleme birimine çevirir (yuvarlayarak, sınırda keserek).
pub fn ms_den_bekleme(ms: f64) -> u16 {
    (ms / BEKLEME_BIRIMI_MS).round().clamp(0.0, f64::from(EN_UZUN_BEKLEME)) as u16
}

#[cfg(test)]
mod testler {
    use super::*;

    fn tus(k: u8, bas: bool, bekleme: u16) -> Olay {
        Olay { tus: MakroTus::Normal(k), bas, bekleme }
    }

    #[test]
    fn olay_kodlama() {
        // A'ya bas, 0x123 bekle
        assert_eq!(tus(0x04, true, 0x123).kodla(), [0x23, 0xa1, 0x02, 0x04]);
        // LShift bırak, bekleme yok
        let o = Olay { tus: MakroTus::Degistirici(0x02), bas: false, bekleme: 0 };
        assert_eq!(o.kodla(), [0x00, 0x20, 0x01, 0x02]);
        // Bekleme 12 bitte kesilir
        assert_eq!(tus(0x04, true, 0xffff).kodla()[..2], [0xff, 0xaf]);
    }

    #[test]
    fn olay_gidis_donus() {
        for bekleme in [0, 1, 0xff, 0x100, 0xfff] {
            for bas in [false, true] {
                for t in [MakroTus::Normal(0x2c), MakroTus::Degistirici(0x40)] {
                    let o = Olay { tus: t, bas, bekleme };
                    assert_eq!(Olay::coz(o.kodla()), Some(o));
                }
            }
        }
        // Klavye dışı tür çalınmaz
        assert_eq!(Olay::coz([0, 0x30, 0, 0]), None);
    }

    #[test]
    fn depo_duzeni() {
        let m0 = Makro { tekrar: 1, olaylar: vec![tus(0x04, true, 5), tus(0x04, false, 0)] };
        let m1 = Makro { tekrar: 3, olaylar: vec![tus(0x05, true, 0)] };
        let d = depo_kodla(&[m0.clone(), m1.clone()]).unwrap();
        assert!(d[..TABLO].iter().all(|&b| b == 0));
        assert_eq!(&d[TABLO..TABLO + 4], &[0x80, 0x00, 0x8c, 0x00]);
        assert_eq!(&d[0x80..0x84], &[2, 0, 1, 0]);
        assert_eq!(&d[0x8c..0x90], &[1, 0, 3, 0]);
        assert_eq!(d.len(), 0x80 + 12 + 8);
        assert_eq!(depo_makrosu(&d, 0), Some(m0));
        assert_eq!(depo_makrosu(&d, 1), Some(m1));
        assert_eq!(depo_makrosu(&d, 2), None);
    }

    #[test]
    fn depo_sinirlari() {
        let bos = Makro::default();
        assert!(depo_kodla(&vec![bos.clone(); EN_COK_MAKRO]).is_ok());
        assert_eq!(depo_kodla(&vec![bos; EN_COK_MAKRO + 1]), Err(MakroHatasi::CokFazlaMakro(EN_COK_MAKRO + 1)));
        let olay_sigan = (DEPO_BOYU - VERI_BASI - 4) / 4;
        let buyuk = Makro { tekrar: 1, olaylar: vec![tus(4, true, 0); olay_sigan] };
        assert_eq!(depo_kodla(std::slice::from_ref(&buyuk)).unwrap().len(), DEPO_BOYU);
        let tasan = Makro { tekrar: 1, olaylar: vec![tus(4, true, 0); olay_sigan + 1] };
        assert!(matches!(depo_kodla(&[tasan]), Err(MakroHatasi::DepoyaSigmiyor(_))));
    }

    #[test]
    fn rec_yuvasi() {
        // Shift bas, A, Shift bırak, B, son
        let y = [0xff, 0x02, 0x04, 0xfe, 0x02, 0x05, 0x00, 0x99];
        let o = rec_coz(&y);
        assert_eq!(o.len(), 6);
        assert_eq!(o[0], Olay { tus: MakroTus::Degistirici(2), bas: true, bekleme: 0 });
        assert_eq!(o[1], tus(0x04, true, 0));
        assert_eq!(o[2], tus(0x04, false, 0));
        assert_eq!(o[3], Olay { tus: MakroTus::Degistirici(2), bas: false, bekleme: 0 });
        assert_eq!(o[5], tus(0x05, false, 0));
        assert!(rec_coz(&[0; 64]).is_empty());
        assert!(rec_coz(&[0xff]).is_empty());
    }

    #[test]
    fn ms_cevirme() {
        assert_eq!(ms_den_bekleme(0.0), 0);
        assert_eq!(ms_den_bekleme(99.0), 10);
        assert_eq!(ms_den_bekleme(-5.0), 0);
        assert_eq!(ms_den_bekleme(1e9), EN_UZUN_BEKLEME);
    }
}
