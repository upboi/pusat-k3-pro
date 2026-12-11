//! Pusat K3 Pro ayar programı: M1-M4 tuş başına renk düzenleyicisi.
//!
//! Klavyeyle konuşma `pusat-core` üzerinden. Hangi firmware'in takılı olduğu PID'den anlaşılır:
//! - Stok (`0C45:5004`, Yol 1): M1-M4 klavyeden okunur, yazma sadece M1-M4 renk setlerine (`0x11`).
//! - QMK (`0C45:5104`, Yol 2): 5 tasarım (M1-M4, MR) bu bilgisayarda saklanır, klavyede canlı modla
//!   gösterilir (sadece RAM, `canli_is.rs`). "Klavyeye kaydet" tasarımı klavyenin flash'ına yazar
//!   (protokol 2; sadece kullanıcı isteyince, firmware sadece değişen sayfaları yazar).
//!
//! Makro bölümü şimdilik sadece bilgisayarda çalışıyor (kütüphane + kodlama); klavyeye makro yazılmıyor.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arka_plan;
mod ayarlar;
mod canli_is;
mod cizim;
#[cfg(feature = "ek-kaynak")]
mod ek_kaynak;
mod hakem;
mod kaynak;
mod lol;
mod muzik;
mod yerlesim;

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use pusat_core::{Alan, HidApi, Klavye, cihaz, koleksiyonlari_listele, led, makro, tus};
use serde::{Deserialize, Serialize};
use tauri::Manager;

/// Programın exe yolu (veri klasöründe). QMK kurulum sihirbazı okur.
const PROGRAM_YOLU: &str = "program_yolu.txt";

/// Aynı anda tek bir klavye işlemi (çift tıklama ile üst üste yazma olmasın).
static KILIT: Mutex<()> = Mutex::new(());

/// Bu derlemedeki ek canlı kaynaklar, Ayarlar'daki listeye eklenir: [değer, ad, açıklama].
#[tauri::command]
fn ek_kaynaklar() -> Vec<[&'static str; 3]> {
    #[cfg(feature = "ek-kaynak")]
    return vec![ek_kaynak::AYAR_SATIRI];
    #[cfg(not(feature = "ek-kaynak"))]
    Vec::new()
}

#[derive(Serialize)]
struct Durum {
    /// Takılı firmware: "stok", "qmk" ya da yok.
    firmware: Option<&'static str>,
    /// Stok firmware'in ayar kanalı bulundu mu (eski alan).
    bulundu: bool,
    orijinal_acik: bool,
    /// QMK canlı mod çalışıyor mu.
    canli: bool,
    /// Canlı mod kendiliğinden durduysa sebebi (bir kez gelir).
    canli_hata: Option<String>,
    /// Klavyeyi şu an süren kaynak (LoL, müzik).
    kaynak: Option<&'static str>,
}

#[derive(Serialize)]
struct Okuma {
    /// M1-M4, her biri 432 bayt (144 LED × RGB).
    setler: Vec<Vec<u8>>,
    /// LED sırasıyla tuş tablosundaki adlar (profil 1).
    adlar: Vec<String>,
}

#[derive(Serialize)]
struct Yazma {
    degisen_led: usize,
    paket: usize,
    /// Bu yazmanın harcadığı flash sayfa döngüsü (paketin değdiği her sayfa bir).
    sayfa_dongusu: usize,
    /// Bu programla bu setin en çok yazılan sayfasının toplam döngüsü (aşınma defterinden).
    en_cok_yazilan: u32,
    yedek: String,
    dogrulandi: bool,
}

#[derive(Serialize)]
struct Onizleme {
    degisen_led: usize,
    paket: usize,
    sayfa_dongusu: usize,
    en_cok_yazilan: u32,
    sayfa_omru: u32,
}

/// Aşınma defteri: bu programın her flash sayfasına kaç kez yazdığı (`0x10` adres uzayında sayfa no).
/// Sadece bu programın yazmalarını sayar; klavyenin kendi kayıtları (MR, M tuşu) ve orijinal program dahil
/// değil. Biçim: her satırda `sayfa sayı`.
fn defter_yolu(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("asinma.txt"))
}

fn defter_oku(yol: &std::path::Path) -> std::collections::BTreeMap<u16, u32> {
    std::fs::read_to_string(yol)
        .unwrap_or_default()
        .lines()
        .filter_map(|s| {
            let mut p = s.split_whitespace();
            Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?))
        })
        .collect()
}

fn defter_yaz(yol: &std::path::Path, d: &std::collections::BTreeMap<u16, u32>) -> Result<(), String> {
    let metin: String = d.iter().map(|(s, n)| format!("{s} {n}\n")).collect();
    std::fs::write(yol, metin).map_err(|e| format!("aşınma defteri yazılamadı: {e}"))
}

/// M setinin sayfaları içinde defterdeki en büyük sayı.
fn setin_en_cok_yazilani(d: &std::collections::BTreeMap<u16, u32>, m: u8) -> u32 {
    let ilk = led::set_adresi(m);
    led::paket_sayfalari(ilk, led::TAMPON_BOYU).map(|s| d.get(&s).copied().unwrap_or(0)).max().unwrap_or(0)
}

fn degisen_led_sayisi(eski: &[u8], yeni: &[u8]) -> usize {
    (0..led::LED_SAYISI).filter(|&i| eski[i * 3..i * 3 + 3] != yeni[i * 3..i * 3 + 3]).count()
}

/// Engelleyen işi arka iş parçacığında çalıştırır (arayüz donmasın).
async fn arkada<T: Send + 'static>(is: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(is).await.map_err(|e| format!("iç hata: {e}"))?
}

fn klavyeyi_ac() -> Result<Klavye, String> {
    if cihaz::orijinal_program_acik() {
        return Err("Orijinal Pusat programı açık. Önce onu kapat (sistem tepsisindeki simgeden de).".into());
    }
    let api = HidApi::new().map_err(|e| format!("HID başlatılamadı: {e}"))?;
    Klavye::ac(&api).map_err(|e| e.to_string())
}

fn seti_oku(k: &Klavye, m: u8) -> Result<Vec<u8>, String> {
    let v = k.renk_oku(led::set_adresi(m), led::TAMPON_BOYU).map_err(|e| e.to_string())?;
    if v.len() != led::TAMPON_BOYU {
        return Err(format!("M{m} eksik okundu"));
    }
    Ok(v)
}

#[tauri::command]
async fn durum() -> Result<Durum, String> {
    arkada(|| {
        let api = HidApi::new().map_err(|e| format!("HID başlatılamadı: {e}"))?;
        let bulundu = koleksiyonlari_listele(&api).iter().any(|k| k.kullanim_sayfasi == cihaz::KULLANIM_SAYFASI);
        let qmk = pusat_core::canli::bul(&api).is_some();
        let firmware = if qmk {
            Some("qmk")
        } else if bulundu {
            Some("stok")
        } else {
            None
        };
        let (canli, canli_hata) = canli_is::durum();
        Ok(Durum {
            firmware,
            bulundu,
            // Orijinal program sadece stok firmware'le konuşabilir.
            orijinal_acik: !qmk && cihaz::orijinal_program_acik(),
            canli,
            canli_hata,
            kaynak: hakem::kaynak_adi(),
        })
    })
    .await
}

#[tauri::command]
async fn oku() -> Result<Okuma, String> {
    arkada(|| {
        let _kilit = KILIT.lock().map_err(|_| "kilit bozuk".to_string())?;
        let k = klavyeyi_ac()?;
        let setler = (1..=4).map(|m| seti_oku(&k, m)).collect::<Result<Vec<_>, _>>()?;
        let (tablo, hata) = k.alan_oku(Alan::Ayar, tus::tablo_adresi(1), tus::TABLO_BOYU);
        if let Some(e) = hata {
            return Err(format!("tuş tablosu okunamadı: {e}"));
        }
        let adlar = tus::tablo_coz(&tablo).iter().map(tus::Tus::ad).collect();
        Ok(Okuma { setler, adlar })
    })
    .await
}

/// Yazmadan önce ne kadar flash harcanacağını hesaplar. Klavyeye hiçbir şey göndermez.
#[tauri::command]
fn yazma_onizleme(app: tauri::AppHandle, m: u8, eski: Vec<u8>, yeni: Vec<u8>) -> Result<Onizleme, String> {
    if !(1..=4).contains(&m) || eski.len() != led::TAMPON_BOYU || yeni.len() != led::TAMPON_BOYU {
        return Err("geçersiz istek".into());
    }
    let plan = led::yazma_plani(m, &eski, &yeni);
    let defter = defter_oku(&defter_yolu(&app)?);
    Ok(Onizleme {
        degisen_led: degisen_led_sayisi(&eski, &yeni),
        paket: plan.len(),
        sayfa_dongusu: led::plan_sayfalari(&plan).len(),
        en_cok_yazilan: setin_en_cok_yazilani(&defter, m),
        sayfa_omru: led::SAYFA_OMRU,
    })
}

/// M setini `eski`den `yeni`ye getirir. Sadece değişen LED'ler yazılır (flash sayfa döngüsü en aza
/// indirilmiş planla, bkz. `led::yazma_plani`).
#[tauri::command]
async fn yaz(app: tauri::AppHandle, m: u8, eski: Vec<u8>, yeni: Vec<u8>) -> Result<Yazma, String> {
    if !(1..=4).contains(&m) || eski.len() != led::TAMPON_BOYU || yeni.len() != led::TAMPON_BOYU {
        return Err("geçersiz yazma isteği".into());
    }
    let klasor = app.path().app_data_dir().map_err(|e| e.to_string())?.join("yedekler");
    let defter_dosyasi = defter_yolu(&app)?;
    arkada(move || {
        let _kilit = KILIT.lock().map_err(|_| "kilit bozuk".to_string())?;
        let k = klavyeyi_ac()?;

        let simdiki = seti_oku(&k, m)?;
        if simdiki != eski {
            return Err(format!(
                "Klavyedeki M{m} son okumadan sonra değişmiş (ör. klavyeden MR ile kayıt). \
                 Hiçbir şey yazılmadı. Önce \"Klavyeden oku\" ile yenile."
            ));
        }

        std::fs::create_dir_all(&klasor).map_err(|e| format!("yedek klasörü açılamadı: {e}"))?;
        let zaman = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let yedek = klasor.join(format!("M{m}_{zaman}.bin"));
        std::fs::write(&yedek, &simdiki).map_err(|e| format!("yedek yazılamadı, hiçbir şey gönderilmedi: {e}"))?;

        let plan = led::yazma_plani(m, &eski, &yeni);
        let sayfalar = led::plan_sayfalari(&plan);
        let degisen_led = degisen_led_sayisi(&eski, &yeni);

        // Defter yazmadan önce güncellenir: yarıda kalsa bile harcanmış sayılır (fazla saymak güvenli).
        let mut defter = defter_oku(&defter_dosyasi);
        for s in &sayfalar {
            *defter.entry(*s).or_insert(0) += 1;
        }
        defter_yaz(&defter_dosyasi, &defter)?;

        if !plan.is_empty() {
            k.sarili(|k| {
                for (adres, veri) in &plan {
                    k.renk_yaz(*adres, veri)?;
                }
                Ok(())
            })
            .map_err(|e| format!("yazma yarıda kaldı: {e}. Yedek: {}", yedek.display()))?;
        }

        let sonra = seti_oku(&k, m)?;
        Ok(Yazma {
            degisen_led,
            paket: plan.len(),
            sayfa_dongusu: sayfalar.len(),
            en_cok_yazilan: setin_en_cok_yazilani(&defter, m),
            yedek: yedek.display().to_string(),
            dogrulandi: sonra == yeni,
        })
    })
    .await
}

#[tauri::command]
fn yedek_klasoru(app: tauri::AppHandle) -> Result<String, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("yedekler").display().to_string())
}

// ---------- QMK (Yol 2): canlı mod ve bilgisayarda saklanan tasarımlar ----------

/// Canlı modu açar ve kareyi (en az 140 LED × RGB) gösterir. Sadece klavyenin RAM'ine yazar.
#[tauri::command]
async fn canli_baslat(kare: Vec<u8>) -> Result<(), String> {
    arkada(move || hakem::onizleme(Some(kare))).await
}

/// Yeni kare. Hemen döner; iş parçacığı sadece değişen LED'leri gönderir.
#[tauri::command]
async fn canli_kare(kare: Vec<u8>) -> Result<(), String> {
    arkada(move || hakem::onizleme(Some(kare))).await
}

/// Canlı modu kapatır; klavye kendi efektine döner.
#[tauri::command]
async fn canli_durdur() -> Result<(), String> {
    arkada(|| hakem::onizleme(None)).await
}

/// M1-M4 ve MR (klavyedeki tasarım yerleriyle aynı).
const TASARIM_SAYISI: usize = pusat_core::canli::TASARIM_SAYISI as usize;

#[derive(Serialize, Deserialize)]
struct TasarimDosyasi {
    surum: u32,
    tasarimlar: Vec<TasarimKaydi>,
}

#[derive(Serialize, Deserialize)]
struct TasarimKaydi {
    ad: String,
    /// 144 LED × RGB (432 bayt), onaltılık. LED no = satır × 20 + sütun; QMK ilk 140'ını kullanır.
    renkler: String,
}

fn hex_yaz(v: &[u8]) -> String {
    v.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_oku(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

fn tasarim_dosyasi(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let klasor = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&klasor).map_err(|e| format!("klasör açılamadı: {e}"))?;
    Ok(klasor.join("tasarimlar.json"))
}

/// 5 tasarım (M1-M4, MR), her biri 432 bayt. Dosya yoksa hepsi sönük. Eski dosyada 4 tasarım varsa MR
/// sönük eklenir.
#[tauri::command]
fn tasarimlari_oku(app: tauri::AppHandle) -> Result<Vec<Vec<u8>>, String> {
    tasarimlari_yukle(&tasarim_dosyasi(&app)?)
}

pub(crate) fn tasarimlari_yukle(yol: &std::path::Path) -> Result<Vec<Vec<u8>>, String> {
    let metin = match std::fs::read_to_string(yol) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(vec![vec![0; led::TAMPON_BOYU]; TASARIM_SAYISI]);
        }
        Err(e) => return Err(format!("tasarımlar okunamadı: {e}")),
    };
    let bozuk = |neden: &str| format!("{} bozuk ({neden}); dokunulmadı, hiçbir şey kaydedilmeyecek.", yol.display());
    let dosya: TasarimDosyasi = serde_json::from_str(&metin).map_err(|e| bozuk(&e.to_string()))?;
    if !(4..=TASARIM_SAYISI).contains(&dosya.tasarimlar.len()) {
        return Err(bozuk("4 ya da 5 tasarım olmalı"));
    }
    let mut setler = dosya
        .tasarimlar
        .iter()
        .map(|t| hex_oku(&t.renkler).filter(|v| v.len() == led::TAMPON_BOYU).ok_or_else(|| bozuk(&t.ad)))
        .collect::<Result<Vec<_>, _>>()?;
    setler.resize(TASARIM_SAYISI, vec![0; led::TAMPON_BOYU]);
    Ok(setler)
}

/// 5 tasarımı kaydeder. Önce geçici dosyaya yazılır, sonra yerine taşınır (yarım dosya kalmasın).
#[tauri::command]
fn tasarimlari_kaydet(app: tauri::AppHandle, setler: Vec<Vec<u8>>) -> Result<(), String> {
    if setler.len() != TASARIM_SAYISI || setler.iter().any(|s| s.len() != led::TAMPON_BOYU) {
        return Err("geçersiz tasarım verisi".into());
    }
    let dosya = TasarimDosyasi {
        surum: 1,
        tasarimlar: setler
            .iter()
            .enumerate()
            .map(|(i, s)| TasarimKaydi { ad: tasarim_adi(i + 1), renkler: hex_yaz(s) })
            .collect(),
    };
    let json = serde_json::to_string_pretty(&dosya).map_err(|e| e.to_string())?;
    let yol = tasarim_dosyasi(&app)?;
    let gecici = yol.with_extension("json.yeni");
    std::fs::write(&gecici, json).map_err(|e| format!("tasarımlar yazılamadı: {e}"))?;
    std::fs::rename(&gecici, &yol).map_err(|e| format!("tasarımlar yazılamadı: {e}"))
}

fn tasarim_adi(n: usize) -> String {
    if n == TASARIM_SAYISI { "MR".into() } else { format!("M{n}") }
}

#[derive(Serialize)]
struct KlavyeTasarimlari {
    /// Firmware tasarım saklamayı biliyor mu (protokol 2).
    destekli: bool,
    protokol: u8,
    /// Klavyede seçili tasarım (0 = efekt).
    secili: u8,
    /// 1-5 sırasıyla, 420 bayt; kayıtlı değilse null.
    tasarimlar: Vec<Option<Vec<u8>>>,
}

/// Klavyede kayıtlı tasarımları okur (sadece okuma).
#[tauri::command]
async fn klavye_tasarimlari() -> Result<KlavyeTasarimlari, String> {
    arkada(|| {
        canli_is::calistir(|c, _| {
            let b = c.merhaba()?;
            if !b.tasarim_var_mi() {
                return Ok(KlavyeTasarimlari { destekli: false, protokol: b.protokol, secili: 0, tasarimlar: vec![] });
            }
            let (b, tasarimlar) = c.tasarimlari_oku()?;
            Ok(KlavyeTasarimlari { destekli: true, protokol: b.protokol, secili: b.secili_tasarim, tasarimlar })
        })
    })
    .await
}

#[derive(Serialize)]
struct KlavyeKaydi {
    /// Silinip yazılan flash sayfası (0 = klavyedeki zaten aynıydı).
    sayfa: u8,
    dogrulandi: bool,
}

/// **Flash'a yazar** (sadece "Klavyeye kaydet" düğmesiyle): `kare`yi `n`. tasarım yerine (1-5) kaydeder.
#[tauri::command]
async fn klavyeye_kaydet(n: u8, kare: Vec<u8>) -> Result<KlavyeKaydi, String> {
    if !(1..=pusat_core::canli::TASARIM_SAYISI).contains(&n) || kare.len() < pusat_core::canli::KARE_BOYU {
        return Err("geçersiz kaydetme isteği".into());
    }
    arkada(move || {
        canli_is::calistir(move |c, tampon| {
            let bilinen = tampon.take();
            let k = c.tasarim_kaydet(n, &kare, bilinen.as_deref())?;
            *tampon = Some(kare);
            Ok(KlavyeKaydi { sayfa: k.sayfa, dogrulandi: k.dogrulandi })
        })
    })
    .await
    .inspect_err(|e| eprintln!("klavyeye_kaydet {n}: {e}"))
}

#[derive(Serialize, Deserialize)]
struct EfektDurumu {
    efekt: u8,
    renk: u8,
    doygunluk: u8,
    parlaklik: u8,
    hiz: u8,
    isik_acik: bool,
    yan_mod: u8,
    isik_dk: u8,
}

#[derive(Serialize)]
struct EfektOkuma {
    destekli: bool,
    durum: Option<EfektDurumu>,
    efekt_sayisi: u8,
    en_parlak: u8,
    /// Klavyede seçili tasarım (0 = efekt görünüyor).
    secili_tasarim: u8,
}

/// Klavyenin kendi efektini okur (sadece okuma).
#[tauri::command]
async fn efekt_oku() -> Result<EfektOkuma, String> {
    arkada(|| {
        canli_is::calistir(|c, _| {
            let b = c.merhaba()?;
            if !b.tasarim_var_mi() {
                return Ok(EfektOkuma { destekli: false, durum: None, efekt_sayisi: 0, en_parlak: 0, secili_tasarim: 0 });
            }
            let e = c.efekt_oku()?;
            let f = e.efekt;
            Ok(EfektOkuma {
                destekli: true,
                durum: Some(EfektDurumu {
                    efekt: f.efekt,
                    renk: f.renk,
                    doygunluk: f.doygunluk,
                    parlaklik: f.parlaklik,
                    hiz: f.hiz,
                    isik_acik: f.isik_acik,
                    yan_mod: f.yan_mod,
                    isik_dk: f.isik_dk,
                }),
                efekt_sayisi: e.efekt_sayisi,
                en_parlak: e.en_parlak,
                secili_tasarim: b.secili_tasarim,
            })
        })
    })
    .await
}

/// Efekti ve ışık ayarlarını değiştirir (RAM'de; klavye 3 sn boşta kalınca bir kez kaydeder).
#[tauri::command]
async fn efekt_ayarla(durum: EfektDurumu, tasarimi_kapat: bool) -> Result<(), String> {
    arkada(move || {
        canli_is::calistir(move |c, _| {
            let e = pusat_core::canli::Efekt {
                efekt: durum.efekt,
                renk: durum.renk,
                doygunluk: durum.doygunluk,
                parlaklik: durum.parlaklik,
                hiz: durum.hiz,
                isik_acik: durum.isik_acik,
                yan_mod: durum.yan_mod,
                isik_dk: durum.isik_dk,
            };
            c.efekt_ayarla(&e, tasarimi_kapat)
        })
    })
    .await
}

// ---------- makrolar (sadece bilgisayarda) ----------

fn makro_dosyasi(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let klasor = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&klasor).map_err(|e| format!("klasör açılamadı: {e}"))?;
    Ok(klasor.join("makrolar.json"))
}

/// Makro kütüphanesi (arayüzün JSON'u). Dosya yoksa boş liste.
#[tauri::command]
fn makrolar_oku(app: tauri::AppHandle) -> Result<String, String> {
    match std::fs::read_to_string(makro_dosyasi(&app)?) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok("[]".into()),
        Err(e) => Err(format!("makrolar okunamadı: {e}")),
    }
}

/// Kütüphaneyi kaydeder. Önce geçici dosyaya yazılır, sonra yerine taşınır (yarım dosya kalmasın).
#[tauri::command]
fn makrolar_kaydet(app: tauri::AppHandle, json: String) -> Result<(), String> {
    serde_json::from_str::<serde_json::Value>(&json).map_err(|e| format!("bozuk makro verisi: {e}"))?;
    let yol = makro_dosyasi(&app)?;
    let gecici = yol.with_extension("json.yeni");
    std::fs::write(&gecici, json).map_err(|e| format!("makrolar yazılamadı: {e}"))?;
    std::fs::rename(&gecici, &yol).map_err(|e| format!("makrolar yazılamadı: {e}"))
}

#[derive(Deserialize)]
struct MakroGirdi {
    tekrar: u8,
    olaylar: Vec<OlayGirdi>,
}

#[derive(Deserialize)]
struct OlayGirdi {
    /// HID kodu ya da değiştirici maskesi.
    kod: u8,
    degistirici: bool,
    bas: bool,
    ms: f64,
}

#[derive(Serialize)]
struct MakroOlcu {
    /// Bütün makroların klavye deposunda kaplayacağı yer (bayt).
    depo_bayt: usize,
    depo_boyu: usize,
    en_cok_makro: usize,
    /// Klavyenin bekleme birimi (ms, hesap).
    birim_ms: f64,
    hata: Option<String>,
}

/// Makroların klavye biçimine kodlanınca ne kadar yer tutacağını hesaplar. Klavyeye bir şey göndermez.
#[tauri::command]
fn makro_olc(makrolar: Vec<MakroGirdi>) -> MakroOlcu {
    let cevrilmis: Vec<makro::Makro> = makrolar
        .into_iter()
        .map(|m| makro::Makro {
            tekrar: m.tekrar,
            olaylar: m
                .olaylar
                .into_iter()
                .map(|o| makro::Olay {
                    tus: if o.degistirici { makro::MakroTus::Degistirici(o.kod) } else { makro::MakroTus::Normal(o.kod) },
                    bas: o.bas,
                    bekleme: makro::ms_den_bekleme(o.ms),
                })
                .collect(),
        })
        .collect();
    let (depo_bayt, hata) = match makro::depo_kodla(&cevrilmis) {
        Ok(d) => (d.len(), None),
        Err(e) => (makro::VERI_BASI + cevrilmis.iter().map(makro::Makro::boy).sum::<usize>(), Some(e.to_string())),
    };
    MakroOlcu {
        depo_bayt,
        depo_boyu: makro::DEPO_BOYU,
        en_cok_makro: makro::EN_COK_MAKRO,
        birim_ms: makro::BEKLEME_BIRIMI_MS,
        hata,
    }
}

fn main() {
    tauri::Builder::default()
        // İlk eklenti olmalı: ikinci kopya açılmaz, var olanın penceresi öne gelir.
        .plugin(tauri_plugin_single_instance::init(|app, argumanlar, _| {
            arka_plan::ikinci_kopya(app, &argumanlar);
        }))
        .setup(|app| {
            arka_plan::kur(app)?;
            let klasor = app.path().app_data_dir()?;
            // QMK kurulum sihirbazı işi bitince programı buradan yeniden açar (`pusat_cli::kurulum`).
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::fs::create_dir_all(&klasor);
                let _ = std::fs::write(klasor.join(PROGRAM_YOLU), exe.display().to_string());
            }
            ayarlar::yukle(klasor.clone());
            kaynak::baslat(klasor);
            Ok(())
        })
        .on_window_event(arka_plan::pencere_olayi)
        .invoke_handler(tauri::generate_handler![
            durum,
            oku,
            yazma_onizleme,
            yaz,
            yedek_klasoru,
            canli_baslat,
            canli_kare,
            canli_durdur,
            tasarimlari_oku,
            tasarimlari_kaydet,
            klavye_tasarimlari,
            klavyeye_kaydet,
            efekt_oku,
            efekt_ayarla,
            makrolar_oku,
            makrolar_kaydet,
            makro_olc,
            arka_plan::acilis_durumu,
            arka_plan::acilis_ayarla,
            ayarlar::ayarlari_oku,
            ayarlar::ayarlari_kaydet,
            ek_kaynaklar
        ])
        .build(tauri::generate_context!())
        .expect("Tauri başlatılamadı")
        .run(|_, olay| {
            // Kapanırken canlı modu kapat: klavye zaman aşımını beklemeden kendi efektine döner.
            if let tauri::RunEvent::Exit = olay {
                canli_is::durdur();
            }
        });
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn hex_gidis_donus() {
        let v: Vec<u8> = (0..=255).collect();
        assert_eq!(hex_oku(&hex_yaz(&v)), Some(v));
        assert_eq!(hex_oku("0g"), None);
        assert_eq!(hex_oku("abc"), None);
        assert_eq!(hex_oku("ğğ"), None);
    }
}
