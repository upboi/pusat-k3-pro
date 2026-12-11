//! Yol 2: QMK'daki canlı mod (raw HID, `docs/CANLI_MOD.md`). Protokol çekirdekte (`pusat_core::canli`).
//! Sadece RAM'e renk yazar, flash'a hiç dokunmaz. Zaman aşımında (ya da `kapat`ta) klavye kendi efektine döner.
//!
//! - `pusat qmk merhaba`: protokol sürümü, LED sayısı.
//! - `pusat qmk goster --led 126=ff0000,127=00ff00 [--sure 60]`: verilen LED'ler o renkte, kalan her şey
//!   sönük. LED eşlemesi için. Süre boyunca canlı modu açık tutar, sonra kapatır.
//! - `pusat qmk kapat`: canlı modu hemen kapatır.

use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};

use pusat_core::HidApi;
use pusat_core::canli::{self, Canli};

type Sonuc<T = ()> = Result<T, Box<dyn Error>>;

/// Bir LED'e verilecek renk: `126=ff0000`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedRenk {
    pub led: u8,
    pub rgb: [u8; 3],
}

pub fn led_renk_coz(s: &str) -> Result<LedRenk, String> {
    let (n, r) = s.split_once('=').ok_or("biçim: LED=RRGGBB")?;
    let led: u8 = n.trim().parse().map_err(|e| format!("{n}: {e}"))?;
    if usize::from(led) >= canli::LED_SAYISI {
        return Err(format!("LED {led}: 0-{} arası olmalı", canli::LED_SAYISI - 1));
    }
    let r = r.trim().trim_start_matches('#');
    if r.len() != 6 {
        return Err(format!("{r}: RRGGBB olmalı"));
    }
    let b = |i: usize| u8::from_str_radix(&r[i..i + 2], 16).map_err(|e| format!("{r}: {e}"));
    Ok(LedRenk { led, rgb: [b(0)?, b(2)?, b(4)?] })
}

fn ac(api: &HidApi, ham: bool) -> Sonuc<Canli> {
    let mut c = Canli::ac(api)?;
    if ham {
        c.izle(crate::ham_izleyici());
    }
    Ok(c)
}

pub fn merhaba(api: &HidApi, ham: bool) -> Sonuc {
    let v = ac(api, ham)?.merhaba()?;
    println!(
        "QMK canlı mod: protokol {}, {} LED, {}x{} matris, canlı {}",
        v.protokol,
        v.led_sayisi,
        v.satir,
        v.sutun,
        if v.canli_acik { "açık" } else { "kapalı" }
    );
    if v.tasarim_var_mi() {
        let ad = |n: u8| if n == 5 { "MR".to_string() } else { format!("M{n}") };
        let kayitli: Vec<String> = (1..=canli::TASARIM_SAYISI).filter(|&n| v.kayitli_mi(n)).map(ad).collect();
        println!(
            "Tasarımlar: kayıtlı {}; seçili {}",
            if kayitli.is_empty() { "yok".into() } else { kayitli.join(", ") },
            if v.secili_tasarim == 0 { "yok (efekt)".into() } else { ad(v.secili_tasarim) }
        );
    } else {
        println!("Tasarım saklama yok (protokol 2 gerekiyor).");
    }
    Ok(())
}

pub fn kapat(api: &HidApi, ham: bool) -> Sonuc {
    ac(api, ham)?.kapat()?;
    println!("Canlı mod kapandı; klavye kendi efektinde.");
    Ok(())
}

pub fn goster(api: &HidApi, ledler: &[LedRenk], sure: u64, ham: bool) -> Sonuc {
    let c = ac(api, ham)?;
    let mut kare = [0u8; canli::KARE_BOYU];
    for l in ledler {
        let i = usize::from(l.led) * 3;
        kare[i..i + 3].copy_from_slice(&l.rgb);
    }
    // Zaman aşımı 3 sn: araç kapanırsa (Ctrl+C) klavye 3 sn içinde kendi efektine döner.
    c.baslat(3000, &kare)?;
    println!("{} LED yandı, kalanlar sönük. {sure} sn açık kalacak (Ctrl+C ile erken biter).", ledler.len());
    let son = Instant::now() + Duration::from_secs(sure);
    while Instant::now() < son {
        sleep(Duration::from_millis(1000));
        c.tut()?;
    }
    c.kapat()?;
    println!("Bitti; klavye kendi efektine döndü.");
    Ok(())
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn coz() {
        assert_eq!(led_renk_coz("126=ff8000"), Ok(LedRenk { led: 126, rgb: [0xFF, 0x80, 0x00] }));
        assert_eq!(led_renk_coz(" 5 = #00FF00 ").unwrap().rgb, [0, 0xFF, 0]);
        assert!(led_renk_coz("140=ffffff").is_err());
        assert!(led_renk_coz("12=fff").is_err());
        assert!(led_renk_coz("12").is_err());
    }
}
