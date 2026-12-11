//! Canlı modu iki taraf ister: editörün önizlemesi (arayüzdeki "Klavyede canlı göster") ve kaynaklar
//! (LoL, müzik; `crate::kaynak`). İkisi birden isterse kaynak kazanır; kaynak bitince önizleme
//! kaldığı yerden sürer, o da yoksa canlı mod kapanır ve klavye seçili tasarımını / efektini gösterir.

use std::sync::{Mutex, MutexGuard};

use crate::canli_is;

struct Hakem {
    onizleme: Option<Vec<u8>>,
    kaynak: Option<(&'static str, Vec<u8>)>,
}

static H: Mutex<Hakem> = Mutex::new(Hakem { onizleme: None, kaynak: None });

fn kilitle() -> MutexGuard<'static, Hakem> {
    H.lock().unwrap_or_else(|e| e.into_inner())
}

fn gonder(kare: &[u8]) -> Result<(), String> {
    if canli_is::calisiyor() { canli_is::kare(kare.to_vec()) } else { canli_is::baslat(kare.to_vec()) }
}

/// Önizleme karesi; `None` = önizleme kapalı. Kaynak çalışıyorsa sadece saklanır.
pub fn onizleme(kare: Option<Vec<u8>>) -> Result<(), String> {
    let mut h = kilitle();
    h.onizleme = kare;
    if h.kaynak.is_some() {
        return Ok(());
    }
    match &h.onizleme {
        Some(k) => gonder(k),
        None => {
            canli_is::durdur();
            Ok(())
        }
    }
}

/// Kaynağın karesi (adıyla); `None` = kaynak susuyor.
pub fn kaynak(kare: Option<(&'static str, Vec<u8>)>) -> Result<(), String> {
    let mut h = kilitle();
    let vardi = h.kaynak.is_some();
    h.kaynak = kare;
    match (&h.kaynak, &h.onizleme) {
        (Some((_, k)), _) => gonder(k),
        (None, Some(o)) if vardi => gonder(o),
        (None, None) if vardi => {
            canli_is::durdur();
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Şu an klavyeyi süren kaynağın adı.
pub fn kaynak_adi() -> Option<&'static str> {
    kilitle().kaynak.as_ref().map(|(ad, _)| *ad)
}
