//! Tuş başına renk tamponundaki LED numaraları.
//!
//! LED no = satır × 20 + sütun (kayıt `08_tus_rengi`). Tampon 144 LED yeri (432 bayt).
//! 120-143 arası henüz bilinmiyor.

/// Tampondaki LED yeri sayısı.
pub const LED_SAYISI: usize = 144;
/// Tampon boyu (LED başına R, G, B).
pub const TAMPON_BOYU: usize = LED_SAYISI * 3;
/// Bir satırdaki LED yeri.
pub const SATIR_GENISLIGI: usize = 20;

/// Doğrulanmış LED numaraları. Diğerleri henüz bilinmiyor.
///
/// Kaynaklar: USB kaydı `08_tus_rengi` ve M2-M4'ün fabrika şablonları. Şablonlar `0x10` ile okundu ve
/// klavyenin kılavuzundaki tuş listeleriyle birebir eşleşti.
const BILINEN: &[(usize, &str)] = &[
    (0, "Esc"),
    (7, "F7"),
    (20, "` (TR: \")"),
    (21, "1"),
    (22, "2"),
    (23, "3"),
    (24, "4"),
    (25, "5"),
    (26, "6"),
    (40, "Tab"),
    (41, "Q"),
    (42, "W"),
    (43, "E"),
    (44, "R"),
    (50, "P"),
    (61, "A"),
    (62, "S"),
    (63, "D"),
    (64, "F"),
    (65, "G"),
    (69, "L"),
    (80, "Sol Shift"),
    (81, "< (ISO)"),
    (82, "Z"),
    (83, "X"),
    (84, "C"),
    (85, "V"),
    (86, "B"),
    (100, "Sol Ctrl"),
    (103, "Boşluk"),
];

/// M1-M4 renk setlerinin `0x10`/`0x11` adresi: M(n) = 0x200 × (n − 1).
pub const SET_ARALIGI: u16 = 0x200;

pub fn set_adresi(m: u8) -> u16 {
    SET_ARALIGI * u16::from(m.clamp(1, 4) - 1)
}

/// Bir pakete sığan LED sayısı (54 bayt).
const PAKET_LED: usize = 18;

/// Flash sayfası (bayt). Firmware her `0x11` paketini hemen yazıyor; paketin değdiği her sayfa bir
/// sil + yaz döngüsü harcıyor (`0x803C`, sayfa başına bir START). Setler flash'ta `0xA700 + 0x200 × (M−1)`
/// adresinde, yani sayfaya hizalı: `0x10` / `0x11` adresinin sayfası = adres / 64.
pub const FLASH_SAYFASI: usize = 64;

/// Veri sayfasına göre sayfa başına garanti edilen en az sil + yaz döngüsü (tipik 100.000).
pub const SAYFA_OMRU: u32 = 10_000;

/// `adres`ten başlayan `uzunluk` baytlık bir paketin değdiği flash sayfaları (`0x10` adres uzayında).
pub fn paket_sayfalari(adres: u16, uzunluk: usize) -> std::ops::RangeInclusive<u16> {
    let ilk = usize::from(adres) / FLASH_SAYFASI;
    let son = (usize::from(adres) + uzunluk.max(1) - 1) / FLASH_SAYFASI;
    ilk as u16..=son as u16
}

/// Bir planın harcadığı sayfa döngüleri: her paket için değdiği her sayfa bir kez.
pub fn plan_sayfalari(plan: &[(u16, Vec<u8>)]) -> Vec<u16> {
    plan.iter().flat_map(|(a, v)| paket_sayfalari(*a, v.len())).collect()
}

/// M setinde `eski`den `yeni`ye geçmek için `0x11` yazmaları: (adres, veri) listesi.
///
/// Flash aşınmasını en aza indirir. Önce **sayfa döngüsü** sayısı, eşitlikte paket sayısı, sonra bayt
/// sayısı en küçük olan plan seçilir (dinamik programlama, kesin en iyi). Değişmeyen LED'ler, aynı
/// sayfadaki değişiklikleri tek pakette birleştirmek için yeniden yazılabilir: aynı değer gider,
/// zararsız. Her paket en fazla 18 LED (54 bayt) ve LED sınırına hizalı.
pub fn yazma_plani(m: u8, eski: &[u8], yeni: &[u8]) -> Vec<(u16, Vec<u8>)> {
    let n = LED_SAYISI.min(eski.len() / 3).min(yeni.len() / 3);
    let degisti: Vec<bool> = (0..n).map(|i| eski[i * 3..i * 3 + 3] != yeni[i * 3..i * 3 + 3]).collect();
    let taban = usize::from(set_adresi(m));

    // en_iyi[j]: LED 0..j arasındaki bütün değişiklikleri karşılayan en ucuz plan.
    // Maliyet: (sayfa döngüsü, paket, bayt). onceki[j]: (nereden gelindi, o adım bir paket mi).
    type Maliyet = (usize, usize, usize);
    let mut en_iyi: Vec<Option<Maliyet>> = vec![None; n + 1];
    let mut onceki: Vec<(usize, bool)> = vec![(0, false); n + 1];
    en_iyi[0] = Some((0, 0, 0));
    for i in 0..n {
        let Some(m0) = en_iyi[i] else { continue };
        let mut adaylar: Vec<(usize, Maliyet, bool)> = Vec::new();
        if degisti[i] {
            // Paket değişen bir LED'de başlar ve biter; arası serbest.
            for son in (i..n.min(i + PAKET_LED)).filter(|&s| degisti[s]) {
                let bayt = (son + 1 - i) * 3;
                let dongu = paket_sayfalari((taban + i * 3) as u16, bayt).count();
                adaylar.push((son + 1, (m0.0 + dongu, m0.1 + 1, m0.2 + bayt), true));
            }
        } else {
            adaylar.push((i + 1, m0, false));
        }
        for (j, maliyet, paket) in adaylar {
            if en_iyi[j].is_none_or(|e| maliyet < e) {
                en_iyi[j] = Some(maliyet);
                onceki[j] = (i, paket);
            }
        }
    }

    let mut plan = Vec::new();
    let mut j = n;
    while j > 0 {
        let (i, paket) = onceki[j];
        if paket {
            plan.push(((taban + i * 3) as u16, yeni[i * 3..j * 3].to_vec()));
        }
        j = i;
    }
    plan.reverse();
    plan
}


/// Doğrulanmış bir adı varsa döndürür.
pub fn ad(led: usize) -> Option<&'static str> {
    BILINEN.iter().find(|(n, _)| *n == led).map(|(_, a)| *a)
}

/// (satır, sütun)
pub fn konum(led: usize) -> (usize, usize) {
    (led / SATIR_GENISLIGI, led % SATIR_GENISLIGI)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn degisiklik_yoksa_yazma_yok() {
        let a = vec![0u8; TAMPON_BOYU];
        assert!(yazma_plani(1, &a, &a).is_empty());
    }

    #[test]
    fn tek_led() {
        let eski = vec![0u8; TAMPON_BOYU];
        let mut yeni = eski.clone();
        yeni[3..6].copy_from_slice(&[1, 2, 3]); // LED 1
        assert_eq!(yazma_plani(2, &eski, &yeni), vec![(0x200 + 3, vec![1, 2, 3])]);
    }

    #[test]
    fn yakinlar_birlesir_uzaklar_ayri() {
        let eski = vec![0u8; TAMPON_BOYU];
        let mut yeni = eski.clone();
        for led in [10, 12, 40] {
            yeni[led * 3] = 0xff;
        }
        let p = yazma_plani(1, &eski, &yeni);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].0, 30); // LED 10..=12
        assert_eq!(p[0].1.len(), 9);
        assert_eq!(p[1].0, 120); // LED 40
    }

    /// İlk plan (karşılaştırma için): sadece yakın LED'leri birleştiriyordu, sayfaya bakmıyordu.
    fn eski_plan(m: u8, eski: &[u8], yeni: &[u8]) -> Vec<(u16, Vec<u8>)> {
        let degisen: Vec<usize> =
            (0..LED_SAYISI).filter(|&i| eski[i * 3..i * 3 + 3] != yeni[i * 3..i * 3 + 3]).collect();
        let mut gruplar: Vec<(usize, usize)> = Vec::new();
        for i in degisen {
            match gruplar.last_mut() {
                Some((bas, son)) if i <= *son + 2 && i - *bas < PAKET_LED => *son = i,
                _ => gruplar.push((i, i)),
            }
        }
        gruplar
            .into_iter()
            .map(|(b, s)| (set_adresi(m) + (b * 3) as u16, yeni[b * 3..(s + 1) * 3].to_vec()))
            .collect()
    }

    /// Basit sözde rastgele sayı (bağımlılık eklememek için).
    fn xorshift(d: &mut u32) -> u32 {
        *d ^= *d << 13;
        *d ^= *d >> 17;
        *d ^= *d << 5;
        *d
    }

    fn uygula(m: u8, eski: &[u8], plan: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let mut t = eski.to_vec();
        for (a, v) in plan {
            let o = usize::from(*a - set_adresi(m));
            t[o..o + v.len()].copy_from_slice(v);
        }
        t
    }

    #[test]
    fn sayfa_hesabi() {
        assert_eq!(paket_sayfalari(0, 3).count(), 1);
        assert_eq!(paket_sayfalari(63, 3).count(), 2); // LED 21 iki sayfaya taşıyor
        assert_eq!(paket_sayfalari(0x200, 54), 8..=8);
        assert_eq!(paket_sayfalari(54, 54), 0..=1);
    }

    #[test]
    fn ayni_sayfadaki_daginik_degisiklikler_tek_pakette() {
        let eski = vec![0u8; TAMPON_BOYU];
        let mut yeni = eski.clone();
        for led in [0, 5, 10, 15] {
            yeni[led * 3 + 1] = 0x80;
        }
        let p = yazma_plani(2, &eski, &yeni);
        assert_eq!(p, vec![(0x200, yeni[0..48].to_vec())]);
        assert_eq!(plan_sayfalari(&p), vec![8]);
        assert_eq!(plan_sayfalari(&eski_plan(2, &eski, &yeni)).len(), 4);
    }

    #[test]
    fn tam_yazma() {
        let eski = vec![0u8; TAMPON_BOYU];
        let yeni = vec![0x11u8; TAMPON_BOYU];
        let p = yazma_plani(1, &eski, &yeni);
        assert_eq!(uygula(1, &eski, &p), yeni);
        // 7 sayfa; 0-5 tam dolu (64 bayt > 54, en az ikişer), 6. yarım: alt sınır 13.
        assert_eq!(plan_sayfalari(&p).len(), 13);
        assert_eq!(plan_sayfalari(&eski_plan(1, &eski, &yeni)).len(), 14);
    }

    /// Rastgele düzenlerde: plan doğru sonucu verir, kurallara uyar ve eski plandan hiç kötü değildir.
    #[test]
    fn rastgele_duzenler() {
        let mut d = 0x1234_5678u32;
        let mut toplam_yeni = 0;
        let mut toplam_eski = 0;
        for tur in 0..2000 {
            let m = (tur % 4 + 1) as u8;
            let eski: Vec<u8> = (0..TAMPON_BOYU).map(|_| (xorshift(&mut d) % 3) as u8).collect();
            let mut yeni = eski.clone();
            let oran = xorshift(&mut d) % 100; // değişen LED yüzdesi
            for led in 0..LED_SAYISI {
                if xorshift(&mut d) % 100 < oran {
                    yeni[led * 3 + (xorshift(&mut d) % 3) as usize] ^= 0x40;
                }
            }
            let p = yazma_plani(m, &eski, &yeni);
            assert_eq!(uygula(m, &eski, &p), yeni);
            for (a, v) in &p {
                assert!(v.len() <= 54);
                crate::cihaz::renk_yazma_denetle(*a, v.len()).unwrap();
            }
            let (yeni_d, eski_d) = (plan_sayfalari(&p).len(), plan_sayfalari(&eski_plan(m, &eski, &yeni)).len());
            assert!(yeni_d <= eski_d, "tur {tur}: {yeni_d} > {eski_d}");
            toplam_yeni += yeni_d;
            toplam_eski += eski_d;
        }
        println!("sayfa döngüsü: eski plan {toplam_eski}, yeni plan {toplam_yeni}");
    }

    #[test]
    fn paket_siniri_asilmaz() {
        let eski = vec![0u8; TAMPON_BOYU];
        let yeni = vec![0xffu8; TAMPON_BOYU];
        let p = yazma_plani(4, &eski, &yeni);
        assert!(p.iter().all(|(_, v)| v.len() <= 54));
        assert_eq!(p.iter().map(|(_, v)| v.len()).sum::<usize>(), TAMPON_BOYU);
        assert_eq!(p[0].0, 0x600);
        // Her parça yazma denetiminden geçmeli.
        for (a, v) in &p {
            crate::cihaz::renk_yazma_denetle(*a, v.len()).unwrap();
        }
    }
}
