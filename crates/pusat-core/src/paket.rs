//! 64 baytlık komut paketleri (bkz. `docs/PROTOKOL.md`).
//!
//! | Bayt | Anlam |
//! |---|---|
//! | 0 | Rapor kimliği `0x04` |
//! | 1-2 | Sağlama toplamı: bayt 3..63'ün toplamı, 16 bit little-endian |
//! | 3 | Komut |
//! | 4 | Uzunluk (yazmada veri uzunluğu, okumada istenen uzunluk) |
//! | 5-6 | Adres, 16 bit little-endian |
//! | 7 | İstekte `0`, cevapta hata kodu (`0` = başarılı) |
//! | 8-63 | Veri |

use crate::hata::Hata;

/// Paket boyu (rapor kimliği dahil).
pub const PAKET_BOYU: usize = 64;
/// Ayar kanalının rapor kimliği.
pub const RAPOR_ID: u8 = 0x04;
/// Bir pakete sığan en fazla veri.
pub const VERI_SINIRI: usize = PAKET_BOYU - 8;

/// Kayıtlarda görülen ya da OpenRGB'den bilinen komutlar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Komut {
    /// İşlemi başlat (`0x01`). Orijinal program her işlemi bununla açıyor.
    Baslat = 0x01,
    /// İşlemi bitir (`0x02`). Flash'a burada yazılıyor olabilir.
    Bitir = 0x02,
    /// Yetenekleri oku (`0x03`). Orijinal program kullanıyor.
    YetenekOku = 0x03,
    /// Ayar alanını oku (`0x05`). Orijinal program kullanıyor.
    AyarOku = 0x05,
    /// Ayar alanına yaz (`0x06`). Henüz kullanılmıyor.
    AyarYaz = 0x06,
    /// Özel renk tamponunu oku (`0x10`). OpenRGB'den; orijinal program kullanmadı.
    RenkOku = 0x10,
    /// Özel renk tamponuna yaz (`0x11`). Henüz kullanılmıyor.
    RenkYaz = 0x11,
}

/// Bayt 3..63'ün toplamı (16 bit, taşma atılır).
pub fn saglama_toplami(paket: &[u8; PAKET_BOYU]) -> u16 {
    paket[3..].iter().fold(0u16, |t, &b| t.wrapping_add(u16::from(b)))
}

/// İstek paketi kurar.
///
/// `uzunluk` bayt 4'e yazılır. Yazma komutlarında `veri.len()` ile aynı olmalı; okuma komutlarında
/// istenen uzunluktur ve `veri` boştur.
pub fn istek(komut: Komut, adres: u16, uzunluk: u8, veri: &[u8]) -> Result<[u8; PAKET_BOYU], Hata> {
    if veri.len() > VERI_SINIRI || usize::from(uzunluk) > VERI_SINIRI {
        return Err(Hata::VeriCokUzun(veri.len().max(usize::from(uzunluk))));
    }
    let mut p = [0u8; PAKET_BOYU];
    p[0] = RAPOR_ID;
    p[3] = komut as u8;
    p[4] = uzunluk;
    p[5..7].copy_from_slice(&adres.to_le_bytes());
    p[8..8 + veri.len()].copy_from_slice(veri);
    let t = saglama_toplami(&p);
    p[1..3].copy_from_slice(&t.to_le_bytes());
    Ok(p)
}

/// Gelen paket, gönderilen isteğin cevabı mı?
///
/// Klavye isteğin başlığını (sağlama toplamı dahil) aynen geri gönderiyor, okumalarda veri kısmını
/// dolduruyor. Başka rapor kimlikli paketler (ör. M1 olayı `03 01 04`) cevap değildir.
pub fn cevap_mi(istek: &[u8; PAKET_BOYU], gelen: &[u8]) -> bool {
    gelen.len() >= PAKET_BOYU && gelen[0] == RAPOR_ID && gelen[3] == istek[3] && gelen[5..7] == istek[5..7]
}

/// Cevabı doğrular ve veri kısmını (bayt 4'teki uzunluk kadar) döndürür.
pub fn cevabi_coz<'a>(istek: &[u8; PAKET_BOYU], gelen: &'a [u8]) -> Result<&'a [u8], Hata> {
    if gelen[1..3] != istek[1..3] {
        return Err(Hata::BozukCevap("sağlama toplamı isteğinkiyle aynı değil"));
    }
    if gelen[7] != 0 {
        return Err(Hata::CihazHatasi { komut: istek[3], kod: gelen[7] });
    }
    let n = usize::from(gelen[4]);
    if n > VERI_SINIRI {
        return Err(Hata::BozukCevap("uzunluk alanı 56'dan büyük"));
    }
    Ok(&gelen[8..8 + n])
}

#[cfg(test)]
mod testler {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }

    /// `istek(...)` ile kayıttaki paketin baş kısmı aynı mı, kalanı sıfır mı?
    fn ayni(p: [u8; PAKET_BOYU], kayit: &str) {
        let k = hex(kayit);
        assert_eq!(&p[..k.len()], &k[..], "paket başı");
        assert!(p[k.len()..].iter().all(|&b| b == 0), "kalan sıfır değil");
    }

    // Kayıt 07_renk
    #[test]
    fn baslat_bitir() {
        ayni(istek(Komut::Baslat, 0, 0, &[]).unwrap(), "04 01 00 01");
        ayni(istek(Komut::Bitir, 0, 0, &[]).unwrap(), "04 02 00 02");
    }

    #[test]
    fn efekt_ve_renk_yazma() {
        ayni(istek(Komut::AyarYaz, 0x00, 1, &[0x06]).unwrap(), "04 0d 00 06 01 00 00 00 06");
        ayni(istek(Komut::AyarYaz, 0x04, 1, &[0x00]).unwrap(), "04 0b 00 06 01 04");
        ayni(istek(Komut::AyarYaz, 0x05, 3, &[0xff, 0, 0]).unwrap(), "04 0d 01 06 03 05 00 00 ff");
        ayni(istek(Komut::AyarYaz, 0x05, 3, &[0x11, 0x22, 0x33]).unwrap(), "04 74 00 06 03 05 00 00 11 22 33");
        ayni(istek(Komut::AyarYaz, 0x05, 3, &[0xaa, 0xbb, 0xcc]).unwrap(), "04 3f 02 06 03 05 00 00 aa bb cc");
    }

    // Kayıt 08_tus_rengi
    #[test]
    fn renk_tamponu_yazma() {
        ayni(istek(Komut::RenkYaz, 0x00b7, 3, &[0xaa, 0xbb, 0xcc]).unwrap(), "04 fc 02 11 03 b7 00 00 aa bb cc");
        ayni(istek(Komut::RenkYaz, 0x017a, 0x36, &[0; 0x36]).unwrap(), "04 c2 00 11 36 7a 01");
    }

    #[test]
    fn okuma_istekleri() {
        ayni(istek(Komut::YetenekOku, 0, 0x2c, &[]).unwrap(), "04 2f 00 03 2c");
        ayni(istek(Komut::AyarOku, 0x00, 0x38, &[]).unwrap(), "04 3d 00 05 38");
        ayni(istek(Komut::AyarOku, 0x2a, 0x38, &[]).unwrap(), "04 67 00 05 38 2a");
        ayni(istek(Komut::AyarOku, 0x54, 0x38, &[]).unwrap(), "04 91 00 05 38 54");
    }

    #[test]
    fn kayittaki_cevap_cozuluyor() {
        let ist = istek(Komut::AyarOku, 0x00, 0x38, &[]).unwrap();
        let mut gelen = hex(
            "04 3d 00 05 38 00 00 00 14 05 03 00 00 aa bb cc 08 00 00 00 00 00 00 00 00 00 00 00 01",
        );
        gelen.resize(PAKET_BOYU, 0);
        assert!(cevap_mi(&ist, &gelen));
        let veri = cevabi_coz(&ist, &gelen).unwrap();
        assert_eq!(veri.len(), 0x38);
        assert_eq!(&veri[..8], &[0x14, 0x05, 0x03, 0x00, 0x00, 0xaa, 0xbb, 0xcc]);
    }

    #[test]
    fn olay_paketi_cevap_sayilmaz() {
        let ist = istek(Komut::YetenekOku, 0, 0x2c, &[]).unwrap();
        let mut olay = vec![0x03, 0x01, 0x04];
        olay.resize(PAKET_BOYU, 0);
        assert!(!cevap_mi(&ist, &olay));
    }

    #[test]
    fn hata_kodu_yakalaniyor() {
        let ist = istek(Komut::RenkOku, 0x200, 0x36, &[]).unwrap();
        let mut gelen = ist.to_vec();
        gelen[7] = 0x01;
        assert!(matches!(cevabi_coz(&ist, &gelen), Err(Hata::CihazHatasi { komut: 0x10, kod: 1 })));
    }

    #[test]
    fn uzun_veri_reddediliyor() {
        assert!(istek(Komut::RenkYaz, 0, 57, &[0; 57]).is_err());
    }
}
