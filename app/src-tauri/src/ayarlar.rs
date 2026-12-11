//! Kaynak ayarları (`%APPDATA%\local.pusat-k3.ayar\ayarlar.json`): hangi M hangi canlı kaynağa bağlı, LoL'a
//! otomatik geçiş, müzik stili, bilgisayar kullanımını klavyeye bildirme. Arayüzdeki Ayarlar bölümü yazar,
//! kaynak yöneticisi (`crate::kaynak`) her karede okur.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kaynak {
    Lol,
    /// İsteğe bağlı ek kaynak (`ek-kaynak` özelliği, `src/ek_kaynak.rs`).
    #[cfg(feature = "ek-kaynak")]
    Ek,
    Muzik,
    /// Bilinmeyen adlar da (ör. bu derlemede olmayan bir kaynak) "yok" sayılır.
    #[serde(other)]
    Yok,
}

#[cfg(feature = "ek-kaynak")]
const M4_VARSAYILAN: Kaynak = Kaynak::Ek;
#[cfg(not(feature = "ek-kaynak"))]
const M4_VARSAYILAN: Kaynak = Kaynak::Yok;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ayarlar {
    /// M1-M4, MR.
    pub kaynaklar: [Kaynak; 5],
    /// LoL maçı başlayınca klavye LoL'a bağlı tasarıma geçsin.
    pub lol_otomatik: bool,
    /// 0: gökkuşağı spektrum (bas solda), 1: ortadan yayılan (bas ortada, renk yüksekliğe göre).
    pub muzik_stili: u8,
    /// Fare / klavye kullanılırken klavyeye haber ver: ışık zaman aşımı ekranla birlikte işlesin.
    pub pc_aktif: bool,
}

impl Default for Ayarlar {
    fn default() -> Self {
        Ayarlar {
            kaynaklar: [Kaynak::Lol, Kaynak::Yok, Kaynak::Yok, M4_VARSAYILAN, Kaynak::Muzik],
            lol_otomatik: true,
            muzik_stili: 0,
            pc_aktif: true,
        }
    }
}

impl Ayarlar {
    /// M (1-5) için kaynak.
    pub fn kaynak(&self, m: u8) -> Kaynak {
        self.kaynaklar.get((m as usize).wrapping_sub(1)).copied().unwrap_or(Kaynak::Yok)
    }

    /// LoL'a bağlı ilk M.
    pub fn lol_tasarimi(&self) -> Option<u8> {
        self.kaynaklar.iter().position(|k| *k == Kaynak::Lol).map(|i| i as u8 + 1)
    }
}

static AYAR: Mutex<Option<(PathBuf, Ayarlar)>> = Mutex::new(None);

fn kilitle() -> MutexGuard<'static, Option<(PathBuf, Ayarlar)>> {
    AYAR.lock().unwrap_or_else(|e| e.into_inner())
}

/// Açılışta bir kez: dosya yoksa ya da bozuksa varsayılanlar.
pub fn yukle(klasor: PathBuf) {
    let yol = klasor.join("ayarlar.json");
    let a = std::fs::read_to_string(&yol).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    *kilitle() = Some((yol, a));
}

pub fn al() -> Ayarlar {
    kilitle().as_ref().map(|(_, a)| a.clone()).unwrap_or_default()
}

#[tauri::command]
pub fn ayarlari_oku() -> Ayarlar {
    al()
}

/// Kaydeder (önce geçici dosya, sonra yerine taşınır) ve hemen geçerli olur.
#[tauri::command]
pub fn ayarlari_kaydet(ayarlar: Ayarlar) -> Result<(), String> {
    let mut k = kilitle();
    let (yol, a) = k.as_mut().ok_or("ayarlar yüklenmedi")?;
    let json = serde_json::to_string_pretty(&ayarlar).map_err(|e| e.to_string())?;
    if let Some(klasor) = yol.parent() {
        std::fs::create_dir_all(klasor).map_err(|e| format!("klasör açılamadı: {e}"))?;
    }
    let gecici = yol.with_extension("json.yeni");
    std::fs::write(&gecici, json).map_err(|e| format!("ayarlar yazılamadı: {e}"))?;
    std::fs::rename(&gecici, &*yol).map_err(|e| format!("ayarlar yazılamadı: {e}"))?;
    *a = ayarlar;
    Ok(())
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn varsayilan_ve_eksik_alan() {
        let a: Ayarlar = serde_json::from_str(r#"{"kaynaklar": ["yok","lol","yok","bilinmeyen","muzik"]}"#).unwrap();
        assert_eq!(a.kaynak(4), Kaynak::Yok);
        assert_eq!(a.lol_tasarimi(), Some(2));
        assert!(a.lol_otomatik && a.pc_aktif);
        assert_eq!(a.kaynak(5), Kaynak::Muzik);
        assert_eq!(a.kaynak(0), Kaynak::Yok);
        assert_eq!(Ayarlar::default().lol_tasarimi(), Some(1));
    }
}
