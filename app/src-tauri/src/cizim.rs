//! Kaynakların kare çizimi için küçük yardımcılar. Kare: 140 LED × RGB (`canli::KARE_BOYU`), LED no =
//! satır × 20 + sütun. Fiziksel yerler `crate::yerlesim`'de.

use pusat_core::canli::KARE_BOYU;

pub type Renk = [u8; 3];

pub const SIYAH: Renk = [0, 0, 0];
pub const BEYAZ: Renk = [255, 255, 255];

/// Tasarımdan (432 bayt da olabilir) bir kare: ilk 140 LED.
pub fn taban(tasarim: &[u8]) -> Vec<u8> {
    let mut k = vec![0; KARE_BOYU];
    let n = tasarim.len().min(KARE_BOYU);
    k[..n].copy_from_slice(&tasarim[..n]);
    k
}

pub fn al(k: &[u8], led: usize) -> Renk {
    [k[led * 3], k[led * 3 + 1], k[led * 3 + 2]]
}

pub fn koy(k: &mut [u8], led: usize, c: Renk) {
    k[led * 3..led * 3 + 3].copy_from_slice(&c);
}

/// a'dan b'ye, t = 0..1.
pub fn karistir(a: Renk, b: Renk, t: f32) -> Renk {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

pub fn olcekle(c: Renk, f: f32) -> Renk {
    let f = f.clamp(0.0, 1.0);
    c.map(|x| (x as f32 * f).round() as u8)
}

/// Ton derece (0 kırmızı, 120 yeşil, 240 mavi), doygunluk ve parlaklık 0..1.
pub fn hsv(ton: f32, s: f32, v: f32) -> Renk {
    let h = ton.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r, g, b].map(|y| ((y + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// 0..1 arasında yumuşak gidip gelen değer (t saniye, hz tur/sn). t = 0'da 0.
pub fn nabiz(t: f32, hz: f32) -> f32 {
    0.5 - 0.5 * (std::f32::consts::TAU * hz * t).cos()
}

/// LED dizisini (baştan sona) `oran` kadar doldurur: dolu kısım `renk`, son LED kısmen, gerisi sönük.
pub fn cubuk(k: &mut [u8], ledler: &[usize], oran: f32, renk: Renk) {
    let dolu = oran.clamp(0.0, 1.0) * ledler.len() as f32;
    for (i, &led) in ledler.iter().enumerate() {
        koy(k, led, olcekle(renk, dolu - i as f32));
    }
}

/// [`cubuk`] gibi, ama her adım bir LED grubu (ör. numpad satırları).
pub fn grup_cubuk(k: &mut [u8], gruplar: &[&[usize]], oran: f32, renk: Renk) {
    let dolu = oran.clamp(0.0, 1.0) * gruplar.len() as f32;
    for (i, grup) in gruplar.iter().enumerate() {
        for &led in *grup {
            koy(k, led, olcekle(renk, dolu - i as f32));
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn renkler() {
        assert_eq!(hsv(0.0, 1.0, 1.0), [255, 0, 0]);
        assert_eq!(hsv(120.0, 1.0, 1.0), [0, 255, 0]);
        assert_eq!(hsv(240.0, 1.0, 1.0), [0, 0, 255]);
        assert_eq!(karistir([0, 0, 0], [200, 100, 50], 0.5), [100, 50, 25]);
        assert!(nabiz(0.0, 1.0) < 1e-6 && (nabiz(0.5, 1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn cubuk_doldurma() {
        let mut k = vec![0; KARE_BOYU];
        cubuk(&mut k, &[1, 2, 3, 4], 0.625, [200, 0, 0]);
        assert_eq!(al(&k, 1), [200, 0, 0]);
        assert_eq!(al(&k, 2), [200, 0, 0]);
        assert_eq!(al(&k, 3), [100, 0, 0]);
        assert_eq!(al(&k, 4), [0, 0, 0]);
    }
}
