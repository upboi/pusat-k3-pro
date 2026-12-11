//! Tuş tablosu (ayar alanı `0x080` / `0x280` / `0x480`, bkz. `docs/PROTOKOL.md`).
//!
//! 20 sütun × 7 satır, sütun sütun dizilmiş, tuş başına 3 bayt. Izgara LED ızgarasıyla aynı:
//! LED no = satır × 20 + sütun. Satır 6 üst şerit (G1-G5, Rec, M1-M4, MR).

use crate::led::SATIR_GENISLIGI;

pub const SUTUN: usize = 20;
pub const SATIR: usize = 7;
pub const KAYIT_BOYU: usize = 3;
/// Bir tablonun bayt boyu (0x1a4).
pub const TABLO_BOYU: usize = SUTUN * SATIR * KAYIT_BOYU;

/// Profil n'nin (1-3) tuş tablosunun ayar alanındaki adresi.
pub fn tablo_adresi(profil: u8) -> u16 {
    0x80 + 0x200 * u16::from(profil.clamp(1, 3) - 1)
}

/// Tablodaki bir kayıt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tus {
    /// `02 00 00`: bu yerde tuş yok.
    Bos,
    /// `02 02 xx`: HID klavye kullanım kodu.
    Normal(u8),
    /// `02 01 xx`: değiştirici bit maskesi.
    Degistirici(u8),
    /// `03 xx yy`: tüketici (medya) kodu, 16 bit little-endian.
    Medya(u16),
    /// `0d a2 0N`: G*N* makro tuşu.
    Makro(u8),
    /// `05 0f 0N`: M*(N+1)* ışık hafızası tuşu.
    IsikHafizasi(u8),
    /// `05 01 NN`: yazılım makrosu *NN*'yi çal (bkz. `makro`).
    YazilimMakrosu(u8),
    /// `05 1a 0N`: klavyede Rec ile kaydedilmiş makro *N*'yi (0-4) çal.
    RecMakrosu(u8),
    /// `05 02 02`: FN. **Asla başka bir şeye atanmaz** (FN + PRTSC kurtarması buna bağlı).
    Fn,
    /// Anlamı çözülmemiş kayıt.
    Bilinmeyen([u8; 3]),
}

impl Tus {
    pub fn coz(b: [u8; 3]) -> Tus {
        match b {
            [0x02, 0x00, 0x00] => Tus::Bos,
            [0x02, 0x02, k] => Tus::Normal(k),
            [0x02, 0x01, m] => Tus::Degistirici(m),
            [0x03, a, b] => Tus::Medya(u16::from_le_bytes([a, b])),
            [0x0d, 0xa2, n] => Tus::Makro(n),
            [0x05, 0x0f, n] if n < 4 => Tus::IsikHafizasi(n + 1),
            [0x05, 0x01, n] => Tus::YazilimMakrosu(n),
            [0x05, 0x1a, n] if n < 5 => Tus::RecMakrosu(n),
            [0x05, 0x02, 0x02] => Tus::Fn,
            _ => Tus::Bilinmeyen(b),
        }
    }

    /// Kısa ad. TR Q klavyede kapak yazısı farklı olan tuşlarda kapak yazısı kullanılır.
    pub fn ad(&self) -> String {
        match *self {
            Tus::Bos => "·".into(),
            Tus::Normal(k) => hid_adi(k).map_or_else(|| format!("k{k:02x}"), str::to_owned),
            Tus::Degistirici(m) => degistirici_adi(m),
            Tus::Medya(k) => match k {
                0xb5 => "Sonraki".into(),
                0xb6 => "Önceki".into(),
                0xcd => "Oynat".into(),
                0xe2 => "Sessiz".into(),
                0xe9 => "Ses+".into(),
                0xea => "Ses-".into(),
                _ => format!("medya{k:03x}"),
            },
            Tus::Makro(n) => format!("G{n}"),
            Tus::IsikHafizasi(n) => format!("M{n}"),
            Tus::YazilimMakrosu(n) => format!("Makro {n}"),
            Tus::RecMakrosu(n) => format!("Rec makrosu G{}", n + 1),
            Tus::Fn => "FN".into(),
            Tus::Bilinmeyen([0x05, 0x19, 0x00]) => "Rec".into(),
            Tus::Bilinmeyen([0x05, 0x25, 0x00]) => "MR".into(),
            Tus::Bilinmeyen([0x05, 0x18, 0x18]) => "Teker modu".into(),
            Tus::Bilinmeyen([a, b, c]) => format!("[{a:02x} {b:02x} {c:02x}]"),
        }
    }
}

/// Bir tablonun (0x1a4 bayt) çözümü. Sıra: LED sırası (satır × 20 + sütun).
pub fn tablo_coz(veri: &[u8]) -> Vec<Tus> {
    let mut sonuc = vec![Tus::Bos; SUTUN * SATIR];
    for sutun in 0..SUTUN {
        for satir in 0..SATIR {
            let i = (sutun * SATIR + satir) * KAYIT_BOYU;
            if let Some(b) = veri.get(i..i + KAYIT_BOYU) {
                sonuc[satir * SATIR_GENISLIGI + sutun] = Tus::coz([b[0], b[1], b[2]]);
            }
        }
    }
    sonuc
}

fn degistirici_adi(m: u8) -> String {
    const ADLAR: [&str; 8] = ["LCtrl", "LShift", "LAlt", "LWin", "RCtrl", "RShift", "RAlt", "RWin"];
    let adlar: Vec<&str> = (0..8).filter(|i| m & (1 << i) != 0).map(|i| ADLAR[i]).collect();
    if adlar.is_empty() { format!("m{m:02x}") } else { adlar.join("+") }
}

/// HID klavye kullanım kodunun adı (TR Q kapak yazısıyla).
pub fn hid_adi(k: u8) -> Option<&'static str> {
    const HARF: [&str; 26] = [
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U",
        "V", "W", "X", "Y", "Z",
    ];
    const RAKAM: [&str; 10] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
    const F: [&str; 12] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];
    const KP: [&str; 9] = ["KP1", "KP2", "KP3", "KP4", "KP5", "KP6", "KP7", "KP8", "KP9"];
    Some(match k {
        0x04..=0x1d => HARF[usize::from(k - 0x04)],
        0x1e..=0x27 => RAKAM[usize::from(k - 0x1e)],
        0x3a..=0x45 => F[usize::from(k - 0x3a)],
        0x59..=0x61 => KP[usize::from(k - 0x59)],
        0x28 => "Enter",
        0x29 => "Esc",
        0x2a => "Bksp",
        0x2b => "Tab",
        0x2c => "Boşluk",
        0x2d => "*",
        0x2e => "-",
        0x2f => "Ğ",
        0x30 => "Ü",
        0x31 => ", (0x31)",
        0x32 => ", (ISO #)",
        0x33 => "Ş",
        0x34 => "İ",
        0x35 => "\"",
        0x36 => "Ö",
        0x37 => "Ç",
        0x38 => ".",
        0x39 => "Caps",
        0x46 => "PrtSc",
        0x47 => "ScrLk",
        0x48 => "Pause",
        0x49 => "Ins",
        0x4a => "Home",
        0x4b => "PgUp",
        0x4c => "Del",
        0x4d => "End",
        0x4e => "PgDn",
        0x4f => "→",
        0x50 => "←",
        0x51 => "↓",
        0x52 => "↑",
        0x53 => "NumLk",
        0x54 => "KP/",
        0x55 => "KP*",
        0x56 => "KP-",
        0x57 => "KP+",
        0x58 => "KPEnter",
        0x62 => "KP0",
        0x63 => "KP.",
        0x64 => "<",
        0x65 => "Menü",
        0x87 => "JIS Ro",
        _ => return None,
    })
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kayitlar_cozuluyor() {
        assert_eq!(Tus::coz([0x02, 0x02, 0x29]), Tus::Normal(0x29));
        assert_eq!(Tus::coz([0x02, 0x01, 0x02]), Tus::Degistirici(0x02));
        assert_eq!(Tus::coz([0x02, 0x00, 0x00]), Tus::Bos);
        assert_eq!(Tus::coz([0x03, 0xcd, 0x00]), Tus::Medya(0xcd));
        assert_eq!(Tus::coz([0x0d, 0xa2, 0x05]), Tus::Makro(5));
        assert_eq!(Tus::coz([0x05, 0x0f, 0x00]), Tus::IsikHafizasi(1));
        assert_eq!(Tus::coz([0x05, 0x0f, 0x03]), Tus::IsikHafizasi(4));
        assert_eq!(Tus::coz([0x05, 0x18, 0x18]), Tus::Bilinmeyen([0x05, 0x18, 0x18]));
        assert_eq!(Tus::coz([0x05, 0x02, 0x02]), Tus::Fn);
        assert_eq!(Tus::coz([0x05, 0x01, 0x07]), Tus::YazilimMakrosu(7));
        assert_eq!(Tus::coz([0x05, 0x1a, 0x04]), Tus::RecMakrosu(4));
        assert_eq!(Tus::coz([0x05, 0x1a, 0x05]), Tus::Bilinmeyen([0x05, 0x1a, 0x05]));
    }

    #[test]
    fn sutun_sutun_dizilim() {
        // Okunan tablonun ilk iki sütunu: Esc ` Tab Caps LShift LCtrl G1 | F1 1 Q A < LWin G2
        let mut v = vec![0u8; TABLO_BOYU];
        let ilk = "02 02 29 02 02 35 02 02 2b 02 02 39 02 01 02 02 01 01 0d a2 01 \
                   02 02 3a 02 02 1e 02 02 14 02 02 04 02 02 64 02 01 08 0d a2 02";
        for (i, b) in ilk.split_whitespace().enumerate() {
            v[i] = u8::from_str_radix(b, 16).unwrap();
        }
        let t = tablo_coz(&v);
        assert_eq!(t[0].ad(), "Esc");
        assert_eq!(t[20].ad(), "\"");
        assert_eq!(t[40].ad(), "Tab");
        assert_eq!(t[60].ad(), "Caps");
        assert_eq!(t[80].ad(), "LShift");
        assert_eq!(t[100].ad(), "LCtrl");
        assert_eq!(t[120].ad(), "G1");
        assert_eq!(t[1].ad(), "F1");
        assert_eq!(t[41].ad(), "Q");
        assert_eq!(t[61].ad(), "A");
        assert_eq!(t[81].ad(), "<");
        assert_eq!(t[101].ad(), "LWin");
        assert_eq!(t[121].ad(), "G2");
    }

    #[test]
    fn profil_adresleri() {
        assert_eq!(tablo_adresi(1), 0x080);
        assert_eq!(tablo_adresi(2), 0x280);
        assert_eq!(tablo_adresi(3), 0x480);
    }
}
