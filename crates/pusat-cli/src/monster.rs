//! Monster'ın güncelleme paketinden (`Upgrade Package.exe`) fabrika firmware'ini okur. Paket **çalıştırılmaz**:
//! PE dosyasının kaynak bölümünden RCDATA 4000 (64 KB SN32F248B imajı) okunur. `tools/extract_firmware.py`'nin
//! Rust hali. Monster'ın indirdiği zip'in içinden de okunabilir (ayıklamak gerekmez, [`zipten_oku`]). Bozuk ya
//! da başka bir dosya verilirse hata döner, çökmez.

/// Windows kaynak türü RCDATA.
const RT_RCDATA: u32 = 10;
/// Paketteki firmware kaynağının numarası.
pub(crate) const FIRMWARE_KAYNAGI: u32 = 4000;
/// Bir kaynak dizinindeki en çok girdi (bozuk dosyada sonsuz döngü olmasın).
const EN_COK_GIRDI: usize = 4096;
/// Alt dizin bayrağı.
const ALT_DIZIN: u32 = 0x8000_0000;

type Sonuc<T> = Result<T, String>;

fn kisa() -> String {
    "dosya beklenenden kısa ya da bozuk".to_string()
}

fn u16_oku(d: &[u8], o: usize) -> Sonuc<u16> {
    let b = d.get(o..o.checked_add(2).ok_or_else(kisa)?).ok_or_else(kisa)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn u32_oku(d: &[u8], o: usize) -> Sonuc<u32> {
    let b = d.get(o..o.checked_add(4).ok_or_else(kisa)?).ok_or_else(kisa)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// `.rsrc` bölümünün sanal adresi ve dosyadaki yeri.
fn kaynak_bolumu(d: &[u8]) -> Sonuc<(u32, usize)> {
    if d.get(..2) != Some(b"MZ") {
        return Err("bir Windows programı değil".into());
    }
    let pe = u32_oku(d, 0x3C)? as usize;
    if d.get(pe..pe.saturating_add(4)) != Some(b"PE\0\0") {
        return Err("bir Windows programı değil".into());
    }
    let bolum_sayisi = usize::from(u16_oku(d, pe + 6)?);
    let secimli_baslik = usize::from(u16_oku(d, pe + 20)?);
    for i in 0..bolum_sayisi {
        let o = pe + 24 + secimli_baslik + 40 * i;
        let ad = d.get(o..o + 8).ok_or_else(kisa)?;
        if ad.split(|&b| b == 0).next() == Some(b".rsrc") {
            return Ok((u32_oku(d, o + 12)?, u32_oku(d, o + 20)? as usize));
        }
    }
    Err("programda kaynak bölümü yok".into())
}

/// Bir kaynak dizininin girdileri: (ad / numara, veri ya da alt dizin ofseti).
fn girdiler(d: &[u8], kok: usize, ofset: u32) -> Sonuc<Vec<(u32, u32)>> {
    let taban = kok.checked_add(ofset as usize).ok_or_else(kisa)?;
    let n = usize::from(u16_oku(d, taban + 12)?) + usize::from(u16_oku(d, taban + 14)?);
    if n > EN_COK_GIRDI {
        return Err(kisa());
    }
    (0..n).map(|i| Ok((u32_oku(d, taban + 16 + 8 * i)?, u32_oku(d, taban + 20 + 8 * i)?))).collect()
}

/// RCDATA kaynağını (numarasıyla) okur.
pub(crate) fn rcdata(d: &[u8], numara: u32) -> Sonuc<Vec<u8>> {
    let (sanal, kok) = kaynak_bolumu(d)?;
    for (tur, e1) in girdiler(d, kok, 0)? {
        if tur != RT_RCDATA || e1 & ALT_DIZIN == 0 {
            continue;
        }
        for (ad, e2) in girdiler(d, kok, e1 & !ALT_DIZIN)? {
            if ad != numara || e2 & ALT_DIZIN == 0 {
                continue;
            }
            let &(_, e3) = girdiler(d, kok, e2 & !ALT_DIZIN)?.first().ok_or_else(kisa)?;
            if e3 & ALT_DIZIN != 0 {
                return Err(kisa());
            }
            let veri_girdisi = kok.checked_add(e3 as usize).ok_or_else(kisa)?;
            let rva = u32_oku(d, veri_girdisi)?;
            let boy = u32_oku(d, veri_girdisi + 4)? as usize;
            let bas = (rva.checked_sub(sanal).ok_or_else(kisa)? as usize).checked_add(kok).ok_or_else(kisa)?;
            return Ok(d.get(bas..bas.checked_add(boy).ok_or_else(kisa)?).ok_or_else(kisa)?.to_vec());
        }
    }
    Err(format!("programda firmware kaynağı ({numara}) yok"))
}

/// Zip'ten açılan dosya en çok bu kadar olabilir (Monster'ın paketi ~3 MB; bozuk arşiv belleği doldurmasın).
const ZIP_EN_COK: usize = 64 << 20;

/// Zip arşivinden adı (son yol parçası, büyük / küçük harf fark etmez) verilen dosyayı açar. Sadece saklanmış
/// (0) ve deflate (8) yöntemleri; şifreli girdiler atlanır.
pub(crate) fn zipten_oku(d: &[u8], ad: &str) -> Sonuc<Vec<u8>> {
    // Merkez dizinin sonu: imza 0x06054b50, dosyanın son 64 KB + 22 baytında.
    let alt = d.len().saturating_sub(0xFFFF + 22);
    let son = (alt..d.len().saturating_sub(21))
        .rev()
        .find(|&i| d[i..i + 4] == [0x50, 0x4B, 0x05, 0x06])
        .ok_or("bir zip arşivi değil")?;
    let girdi_sayisi = usize::from(u16_oku(d, son + 10)?);
    let mut o = u32_oku(d, son + 16)? as usize;
    for _ in 0..girdi_sayisi.min(EN_COK_GIRDI) {
        if u32_oku(d, o)? != 0x0201_4B50 {
            return Err(kisa());
        }
        let bayraklar = u16_oku(d, o + 8)?;
        let yontem = u16_oku(d, o + 10)?;
        let sikisik = u32_oku(d, o + 20)? as usize;
        let acik = u32_oku(d, o + 24)? as usize;
        let (n, e, y) = (usize::from(u16_oku(d, o + 28)?), usize::from(u16_oku(d, o + 30)?), usize::from(u16_oku(d, o + 32)?));
        let yerel = u32_oku(d, o + 42)? as usize;
        let tam_ad = d.get(o + 46..o + 46 + n).ok_or_else(kisa)?;
        o += 46 + n + e + y;
        let son_parca = tam_ad.rsplit(|&b| b == b'/' || b == b'\\').next().unwrap_or(tam_ad);
        if !son_parca.eq_ignore_ascii_case(ad.as_bytes()) || bayraklar & 1 != 0 {
            continue;
        }
        if acik > ZIP_EN_COK {
            return Err("arşivdeki dosya beklenenden büyük".into());
        }
        if u32_oku(d, yerel)? != 0x0403_4B50 {
            return Err(kisa());
        }
        let bas = yerel + 30 + usize::from(u16_oku(d, yerel + 26)?) + usize::from(u16_oku(d, yerel + 28)?);
        let veri = d.get(bas..bas.checked_add(sikisik).ok_or_else(kisa)?).ok_or_else(kisa)?;
        let cikan = match yontem {
            0 => veri.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(veri, acik).map_err(|_| "arşiv bozuk")?,
            _ => return Err(format!("arşiv desteklenmeyen yöntemle sıkıştırılmış ({yontem})")),
        };
        if cikan.len() != acik {
            return Err("arşiv bozuk".into());
        }
        return Ok(cikan);
    }
    Err(format!("arşivde \"{ad}\" yok"))
}

#[cfg(test)]
mod testler {
    use super::*;
    use std::path::Path;

    /// Elle kurulmuş zip: (ad, yöntem, veri).
    fn zip_kur(girdiler: &[(&str, u16, &[u8])]) -> Vec<u8> {
        let mut z = Vec::new();
        let mut merkez = Vec::new();
        for (ad, yontem, veri) in girdiler {
            let sikisik = if *yontem == 8 { miniz_oxide::deflate::compress_to_vec(veri, 6) } else { veri.to_vec() };
            let yerel = z.len() as u32;
            z.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
            z.extend_from_slice(&[20, 0, 0, 0]);
            z.extend_from_slice(&yontem.to_le_bytes());
            z.extend_from_slice(&[0; 8]); // saat, tarih, crc
            z.extend_from_slice(&(sikisik.len() as u32).to_le_bytes());
            z.extend_from_slice(&(veri.len() as u32).to_le_bytes());
            z.extend_from_slice(&(ad.len() as u16).to_le_bytes());
            z.extend_from_slice(&[0, 0]);
            z.extend_from_slice(ad.as_bytes());
            z.extend_from_slice(&sikisik);
            merkez.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
            merkez.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
            merkez.extend_from_slice(&yontem.to_le_bytes());
            merkez.extend_from_slice(&[0; 8]);
            merkez.extend_from_slice(&(sikisik.len() as u32).to_le_bytes());
            merkez.extend_from_slice(&(veri.len() as u32).to_le_bytes());
            merkez.extend_from_slice(&(ad.len() as u16).to_le_bytes());
            merkez.extend_from_slice(&[0; 12]);
            merkez.extend_from_slice(&yerel.to_le_bytes());
            merkez.extend_from_slice(ad.as_bytes());
        }
        let ofset = z.len() as u32;
        z.extend_from_slice(&merkez);
        z.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
        z.extend_from_slice(&[0; 4]);
        z.extend_from_slice(&(girdiler.len() as u16).to_le_bytes());
        z.extend_from_slice(&(girdiler.len() as u16).to_le_bytes());
        z.extend_from_slice(&(merkez.len() as u32).to_le_bytes());
        z.extend_from_slice(&ofset.to_le_bytes());
        z.extend_from_slice(&[0, 0]);
        z
    }

    #[test]
    fn zipten() {
        let icerik: Vec<u8> = (0..5000u32).map(|i| (i * 7 % 251) as u8).collect();
        let z = zip_kur(&[("Pusat_K3_Driver/kurulum.exe", 0, b"baska"), ("Pusat_K3_Driver/Upgrade Package.exe", 8, &icerik)]);
        assert_eq!(zipten_oku(&z, "upgrade package.exe").unwrap(), icerik);
        assert_eq!(zipten_oku(&z, "kurulum.exe").unwrap(), b"baska");
        assert!(zipten_oku(&z, "yok.exe").is_err());
        assert!(zipten_oku(&z[..z.len() - 30], "kurulum.exe").is_err(), "kesik arşiv");
        assert!(zipten_oku(b"PK", "x").is_err());
        assert!(zipten_oku(&[], "x").is_err());
    }

    #[test]
    fn bozuk_dosyalar_cokertmez() {
        assert!(rcdata(&[], FIRMWARE_KAYNAGI).is_err());
        assert!(rcdata(b"MZ", FIRMWARE_KAYNAGI).is_err());
        let mut d = vec![0u8; 0x200];
        d[..2].copy_from_slice(b"MZ");
        d[0x3C..0x40].copy_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
        assert!(rcdata(&d, FIRMWARE_KAYNAGI).is_err(), "taşan PE ofseti");
        d[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        d[0x80..0x84].copy_from_slice(b"PE\0\0");
        d[0x86..0x88].copy_from_slice(&0xFFFFu16.to_le_bytes());
        assert!(rcdata(&d, FIRMWARE_KAYNAGI).is_err(), "çok bölüm, dosya kısa");
    }

    /// Gerçek paketle (sadece yerindeyse; üreticinin dosyası depoda yok).
    #[test]
    fn gercek_paket() {
        let yol = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Pusat_K3_Driver/Upgrade Package.exe");
        let Ok(d) = std::fs::read(yol) else { return };
        let fw = rcdata(&d, FIRMWARE_KAYNAGI).expect("firmware kaynağı okunmalı");
        assert_eq!(fw.len(), 0x10000);
        let fabrika = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../re/firmware/firmware.bin");
        if let Ok(f) = std::fs::read(fabrika) {
            assert_eq!(fw, f, "Python betiğinin çıkardığıyla aynı");
        }
    }
}
