//! M1: League of Legends. Veri Riot'un resmi yerel API'sinden (Live Client Data API): sadece maç sırasında
//! `https://127.0.0.1:2999` üzerinde açık. Oyunun belleğine ya da sürecine dokunulmaz (`docs/GUVENLIK.md`,
//! anti-cheat). Bekleme süreleri bu API'de yok; bilerek tahmin edilmiyor.
//!
//! Klavyede, M1 seçiliyken tasarımın üstünde:
//! - F1-F12: can çubuğu (yeşil → kırmızı). Ölünce geri kalan her şey kararır, F1-F12 yeniden doğma sayacı.
//! - Numpad: mana / enerji / öfke çubuğu, aşağıdan yukarı.
//! - Can %25'in altında: tasarımda sönük olan tuşlar kırmızı nabız atar.
//! - Harcanmamış yetenek puanı: yükseltilebilen Q W E R yanıp söner (Ctrl + tuş).
//! - Olaylar bütün klavyede: hızlıca yanar, yavaşça söner: kill ve çoklu kill altın, takımın ejder / baron / alamet / boşluk böcekleri hedefin renginde. Oyun sonu (sonuç
//!   GameEnd olayında): zafer komple mavi, yenilgi komple kırmızı.

use std::collections::HashMap;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::cizim::{self, Renk};
use crate::yerlesim::{self, KONUM};

const ADRES: &str = "https://127.0.0.1:2999/liveclientdata/allgamedata";
/// Bu kadar veri gelmezse maç bitmiş sayılır.
const VERI_OMRU: Duration = Duration::from_secs(5);
/// Oyun sonu gösterisi; bitince M1 bırakılır.
pub const SONUC_SURESI: Duration = Duration::from_secs(8);

const F_SIRA: [usize; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
/// Numpad satırları, aşağıdan yukarı (0 , / 1 2 3 Enter / 4 5 6 / 7 8 9 + / Num / * -).
const NUMPAD: [&[usize]; 5] = [&[118, 119], &[97, 98, 99, 109], &[77, 78, 79], &[57, 58, 59, 110], &[37, 38, 39, 107]];
const QWER: [usize; 4] = [41, 42, 43, 44];
const ALTIN: Renk = [255, 170, 0];

#[derive(Debug, Clone, Default)]
struct Olay {
    id: i64,
    ad: String,
    katil: String,
    sonuc: String,
    ejder: String,
    seri: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Veri {
    can: f32,
    can_max: f32,
    kaynak_turu: String,
    kaynak: f32,
    kaynak_max: f32,
    seviye: u32,
    yetenek: [u32; 4],
    olu: bool,
    dogma: f32,
    takimim: Option<String>,
    /// Oyuncu adı (Riot kimliği, oyun içi ad, eski sihirdar adı) → takım.
    takimlar: HashMap<String, String>,
    adlarim: Vec<String>,
    olaylar: Vec<Olay>,
}

fn sayi(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}

fn yazi(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn adlar(p: &Value) -> Vec<String> {
    ["riotId", "riotIdGameName", "summonerName"].iter().map(|k| yazi(&p[*k])).filter(|s| !s.is_empty()).collect()
}

impl Veri {
    /// `allgamedata` cevabı. İzleyici modunda (aktif oyuncu yok) ya da yükleme ekranında `None`.
    fn coz(v: &Value) -> Option<Veri> {
        if v["gameData"]["gameMode"].as_str() == Some("TFT") {
            return None;
        }
        let ap = v.get("activePlayer")?;
        let st = ap.get("championStats")?;
        let can_max = sayi(&st["maxHealth"]);
        if can_max <= 0.0 {
            return None;
        }
        let mut adlarim = adlar(ap);
        let mut takimlar = HashMap::new();
        let mut ben: Option<&Value> = None;
        for p in v["allPlayers"].as_array().into_iter().flatten() {
            let a = adlar(p);
            if ben.is_none() && a.iter().any(|x| adlarim.contains(x)) {
                ben = Some(p);
                adlarim.extend(a.iter().cloned());
            }
            for x in a {
                takimlar.insert(x, yazi(&p["team"]));
            }
        }
        let olaylar = v["events"]["Events"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| Olay {
                id: e["EventID"].as_i64().unwrap_or(-1),
                ad: yazi(&e["EventName"]),
                katil: yazi(&e["KillerName"]),
                sonuc: yazi(&e["Result"]),
                ejder: yazi(&e["DragonType"]),
                seri: e["KillStreak"].as_i64().unwrap_or(0),
            })
            .collect();
        Some(Veri {
            can: sayi(&st["currentHealth"]),
            can_max,
            kaynak_turu: yazi(&st["resourceType"]),
            kaynak: sayi(&st["resourceValue"]),
            kaynak_max: sayi(&st["resourceMax"]),
            seviye: ap["level"].as_u64().unwrap_or(1) as u32,
            yetenek: ["Q", "W", "E", "R"].map(|k| ap["abilities"][k]["abilityLevel"].as_u64().unwrap_or(0) as u32),
            olu: ben.and_then(|p| p["isDead"].as_bool()).unwrap_or(false),
            dogma: ben.map(|p| sayi(&p["respawnTimer"])).unwrap_or(0.0),
            takimim: ben.map(|p| yazi(&p["team"])),
            takimlar,
            adlarim,
            olaylar,
        })
    }

    fn benim(&self, ad: &str) -> bool {
        !ad.is_empty() && self.adlarim.iter().any(|a| a == ad)
    }

    fn takimimdan(&self, ad: &str) -> bool {
        self.takimim.is_some() && self.takimlar.get(ad) == self.takimim.as_ref()
    }

    /// Q W E R'den biri (0-3) şimdi yükseltilebilir mi? Temel yetenek n. dereceye 2n-1. seviyede,
    /// ulti 6 / 11 / 16'da. (Udyr gibi kuralı farklı şampiyonlarda yanılabilir.)
    fn yukseltilebilir(&self, i: usize) -> bool {
        let harcanan: u32 = self.yetenek.iter().sum();
        if self.seviye <= harcanan {
            return false;
        }
        let d = self.yetenek[i];
        if i == 3 { d < 3 && self.seviye >= [6, 11, 16][d as usize] } else { d < 5 && self.seviye > 2 * d }
    }
}

fn kaynak_rengi(tur: &str) -> Option<Renk> {
    match tur {
        "MANA" => Some([0, 90, 255]),
        "ENERGY" => Some([255, 210, 0]),
        "NONE" | "SHIELD" | "" => None,
        _ => Some([255, 50, 0]), // öfke, ısı, kan kuyusu...
    }
}

fn ejder_rengi(tur: &str) -> Renk {
    match tur {
        "Fire" => [255, 50, 0],
        "Earth" => [200, 110, 30],
        "Water" => [0, 150, 255],
        "Air" => [210, 235, 255],
        "Hextech" => [0, 230, 255],
        "Chemtech" => [90, 255, 40],
        "Elder" => [235, 200, 255],
        _ => [255, 120, 0],
    }
}

#[derive(Debug, Clone, Copy)]
enum Gosteri {
    Kill,
    CokluKill,
    Hedef(Renk),
}

impl Gosteri {
    fn sure(self) -> f32 {
        match self {
            Gosteri::Kill => 1.4,
            Gosteri::CokluKill => 2.2,
            Gosteri::Hedef(_) => 2.0,
        }
    }

    fn renk(self) -> Renk {
        match self {
            Gosteri::Kill | Gosteri::CokluKill => ALTIN,
            Gosteri::Hedef(r) => r,
        }
    }
}

/// Gösterinin gücü (0..1): hızlıca yanar, kısa bir an tam kalır, sonra yavaşça söner.
fn gosteri_gucu(g: Gosteri, s: f32) -> f32 {
    const YANMA: f32 = 0.08;
    const TAM: f32 = 0.25;
    if s < YANMA {
        s / YANMA
    } else if s < TAM {
        1.0
    } else {
        (1.0 - (s - TAM) / (g.sure() - TAM)).clamp(0.0, 1.0)
    }
}

pub struct Lol {
    alici: mpsc::Receiver<Option<Veri>>,
    veri: Option<Veri>,
    son_veri: Option<Instant>,
    /// En son işlenen olay. `None`: bu maçta henüz veri yok (ilk veride eski olaylar atlanır).
    son_olay: Option<i64>,
    gosteriler: Vec<(Instant, Gosteri)>,
    /// Ölümün başındaki yeniden doğma süresi.
    olum: Option<f32>,
    /// Oyun sonu: başlangıcı, zafer mi.
    sonuc: Option<(Instant, bool)>,
}

impl Lol {
    pub fn yeni() -> Lol {
        let (gonder, alici) = mpsc::channel();
        let _ = std::thread::Builder::new().name("lol".into()).spawn(move || sorgula(gonder));
        Lol { alici, veri: None, son_veri: None, son_olay: None, gosteriler: Vec::new(), olum: None, sonuc: None }
    }

    pub fn guncelle(&mut self) {
        while let Ok(v) = self.alici.try_recv() {
            if let Some(v) = v {
                self.yeni_veri(v);
                self.son_veri = Some(Instant::now());
            }
        }
        if self.son_veri.is_some_and(|t| t.elapsed() > VERI_OMRU) {
            self.sifirla();
        }
        self.gosteriler.retain(|(bas, g)| bas.elapsed().as_secs_f32() < g.sure());
    }

    fn sifirla(&mut self) {
        self.veri = None;
        self.son_veri = None;
        self.son_olay = None;
        self.gosteriler.clear();
        self.olum = None;
        self.sonuc = None;
    }

    #[cfg(test)]
    fn bos() -> Lol {
        Lol {
            alici: mpsc::channel().1,
            veri: None,
            son_veri: None,
            son_olay: None,
            gosteriler: Vec::new(),
            olum: None,
            sonuc: None,
        }
    }

    /// Maç sürüyor (API cevap veriyor).
    pub fn oyunda(&self) -> bool {
        self.veri.is_some()
    }

    /// Maç bitti ve sonuç gösterisi de bitti.
    pub fn bitti(&self) -> bool {
        self.sonuc.is_some_and(|(t, _)| t.elapsed() >= SONUC_SURESI)
    }

    fn yeni_veri(&mut self, v: Veri) {
        let simdi = Instant::now();
        let en_son = v.olaylar.iter().map(|o| o.id).max().unwrap_or(-1);
        if let Some(son) = self.son_olay {
            for o in v.olaylar.iter().filter(|o| o.id > son) {
                self.olay(o, &v, simdi);
            }
        }
        self.son_olay = Some(self.son_olay.map_or(en_son, |s| s.max(en_son)));
        self.olum = if v.olu { Some(self.olum.unwrap_or(0.0).max(v.dogma).max(1.0)) } else { None };
        self.veri = Some(v);
    }

    fn olay(&mut self, o: &Olay, v: &Veri, simdi: Instant) {
        let g = match o.ad.as_str() {
            "ChampionKill" if v.benim(&o.katil) => Gosteri::Kill,
            "Multikill" if v.benim(&o.katil) && o.seri >= 2 => Gosteri::CokluKill,
            "DragonKill" if v.takimimdan(&o.katil) => Gosteri::Hedef(ejder_rengi(&o.ejder)),
            "BaronKill" if v.takimimdan(&o.katil) => Gosteri::Hedef([140, 0, 255]),
            "HeraldKill" if v.takimimdan(&o.katil) => Gosteri::Hedef([190, 60, 255]),
            "HordeKill" if v.takimimdan(&o.katil) => Gosteri::Hedef([110, 40, 220]),
            "GameEnd" => {
                self.sonuc = Some((simdi, o.sonuc == "Win"));
                return;
            }
            _ => return,
        };
        self.gosteriler.push((simdi, g));
    }

    /// M1 tasarımının (`taban`) üstüne bu anın karesi. Maç yoksa ya da sonuç gösterisi bittiyse `None`.
    pub fn kare(&self, taban: &[u8], t: f32) -> Option<Vec<u8>> {
        let v = self.veri.as_ref()?;
        let mut k = cizim::taban(taban);
        if let Some((bas, zafer)) = self.sonuc {
            let s = bas.elapsed();
            if s >= SONUC_SURESI {
                return None;
            }
            sonuc_ciz(&mut k, zafer, s.as_secs_f32());
            return Some(k);
        }
        if let Some(toplam) = self.olum {
            for &(led, _, _) in KONUM {
                let c = cizim::al(&k, led);
                cizim::koy(&mut k, led, cizim::olcekle(c, 0.12));
            }
            let ilerleme = 1.0 - v.dogma / toplam;
            let renk = cizim::karistir([255, 40, 40], [40, 255, 90], ilerleme);
            cizim::cubuk(&mut k, &F_SIRA, ilerleme, renk);
        } else {
            let oran = (v.can / v.can_max).clamp(0.0, 1.0);
            if oran < 0.25 {
                let kirmizi = cizim::olcekle([255, 0, 0], 0.12 + 0.6 * cizim::nabiz(t, 1.2));
                for &(led, _, _) in KONUM {
                    if yerlesim::tus_mu(led) && cizim::al(taban, led) == cizim::SIYAH {
                        cizim::koy(&mut k, led, kirmizi);
                    }
                }
            }
            cizim::cubuk(&mut k, &F_SIRA, oran, cizim::hsv(120.0 * oran, 1.0, 1.0));
            if let Some(r) = kaynak_rengi(&v.kaynak_turu)
                && v.kaynak_max > 0.0
            {
                cizim::grup_cubuk(&mut k, &NUMPAD, v.kaynak / v.kaynak_max, r);
            }
            let yanip = cizim::nabiz(t, 1.5);
            for (i, &led) in QWER.iter().enumerate() {
                if v.yukseltilebilir(i) {
                    let c = cizim::karistir(cizim::al(&k, led), [255, 235, 150], yanip);
                    cizim::koy(&mut k, led, c);
                }
            }
        }
        for &(bas, g) in &self.gosteriler {
            gosteri_ciz(&mut k, g, bas.elapsed().as_secs_f32());
        }
        Some(k)
    }
}

/// Bütün klavye (tuşlar, şeritler, üst şerit) gösterinin rengine.
fn gosteri_ciz(k: &mut [u8], g: Gosteri, s: f32) {
    let guc = gosteri_gucu(g, s);
    for &(led, _, _) in KONUM {
        let c = cizim::karistir(cizim::al(k, led), g.renk(), guc);
        cizim::koy(k, led, c);
    }
}

/// Zafer komple mavi, yenilgi komple kırmızı; son saniyede söner.
fn sonuc_ciz(k: &mut [u8], zafer: bool, s: f32) {
    let son = (SONUC_SURESI.as_secs_f32() - s).clamp(0.0, 1.0);
    let renk = cizim::olcekle(if zafer { [0, 0, 255] } else { [255, 0, 0] }, son);
    for &(led, _, _) in KONUM {
        cizim::koy(k, led, renk);
    }
}

/// Arka planda API'yi sorgular: maç varken 4 kez/sn, yokken 2 sn'de bir.
fn sorgula(gonder: mpsc::Sender<Option<Veri>>) {
    // Oyunun sertifikası Riot'un kendi kökünden imzalı. Adres sabit ve sadece bu makine (127.0.0.1), gönderilen
    // hiçbir şey yok; bu yüzden sertifika doğrulanmıyor.
    let Ok(tls) = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .build()
    else {
        return;
    };
    let ajan = ureq::AgentBuilder::new().tls_connector(Arc::new(tls)).timeout(Duration::from_millis(800)).build();
    loop {
        let veri = ajan
            .get(ADRES)
            .call()
            .ok()
            .and_then(|r| r.into_string().ok())
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| Veri::coz(&v));
        let var = veri.is_some();
        if gonder.send(veri).is_err() {
            return;
        }
        std::thread::sleep(if var { Duration::from_millis(250) } else { Duration::from_secs(2) });
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    fn ornek() -> Value {
        serde_json::json!({
            "activePlayer": {
                "riotId": "Ben#TR1", "riotIdGameName": "Ben", "summonerName": "Ben#TR1", "level": 7,
                "abilities": {"Q": {"abilityLevel": 3}, "W": {"abilityLevel": 1}, "E": {"abilityLevel": 1}, "R": {"abilityLevel": 1}},
                "championStats": {"currentHealth": 300.0, "maxHealth": 1200.0, "resourceType": "MANA", "resourceValue": 200.0, "resourceMax": 400.0}
            },
            "allPlayers": [
                {"riotId": "Ben#TR1", "riotIdGameName": "Ben", "team": "ORDER", "isDead": false, "respawnTimer": 0.0},
                {"riotId": "Dost#TR1", "riotIdGameName": "Dost", "team": "ORDER", "isDead": false, "respawnTimer": 0.0},
                {"riotId": "Rakip#TR1", "riotIdGameName": "Rakip", "team": "CHAOS", "isDead": true, "respawnTimer": 12.0}
            ],
            "events": {"Events": [
                {"EventID": 0, "EventName": "GameStart"},
                {"EventID": 1, "EventName": "ChampionKill", "KillerName": "Ben", "VictimName": "Rakip"},
                {"EventID": 2, "EventName": "DragonKill", "KillerName": "Dost", "DragonType": "Fire"}
            ]}
        })
    }

    #[test]
    fn cozme() {
        let v = Veri::coz(&ornek()).unwrap();
        assert_eq!(v.seviye, 7);
        assert_eq!(v.yetenek, [3, 1, 1, 1]);
        assert_eq!(v.takimim.as_deref(), Some("ORDER"));
        assert!(v.benim("Ben") && v.takimimdan("Dost") && !v.takimimdan("Rakip"));
        assert_eq!(v.olaylar.len(), 3);
        // 7. seviye, 6 puan harcanmış: Q 4'e (7 > 6) ve W / E 2'ye çıkabilir, R 2 için 11 gerekir.
        assert_eq!([0, 1, 2, 3].map(|i| v.yukseltilebilir(i)), [true, true, true, false]);
        assert!(Veri::coz(&serde_json::json!({"allPlayers": []})).is_none());
    }

    #[test]
    fn olaylar_ilk_veride_atlanir_sonra_islenir() {
        let mut l = Lol::bos();
        let mut j = ornek();
        l.yeni_veri(Veri::coz(&j).unwrap());
        assert!(l.gosteriler.is_empty(), "uygulama maç ortasında açılınca eski olaylar oynatılmaz");
        j["events"]["Events"].as_array_mut().unwrap().push(serde_json::json!(
            {"EventID": 3, "EventName": "ChampionKill", "KillerName": "Ben", "VictimName": "Rakip"}));
        j["events"]["Events"].as_array_mut().unwrap().push(serde_json::json!(
            {"EventID": 4, "EventName": "GameEnd", "Result": "Win"}));
        l.yeni_veri(Veri::coz(&j).unwrap());
        assert_eq!(l.gosteriler.len(), 1);
        assert!(l.sonuc.is_some_and(|(_, z)| z));
    }

    #[test]
    fn gosteri_hizli_yanar_yavas_soner() {
        let g = Gosteri::Kill;
        assert_eq!(gosteri_gucu(g, 0.0), 0.0);
        assert!((gosteri_gucu(g, 0.04) - 0.5).abs() < 1e-3);
        assert_eq!(gosteri_gucu(g, 0.2), 1.0);
        assert!((gosteri_gucu(g, 0.825) - 0.5).abs() < 1e-3);
        assert_eq!(gosteri_gucu(g, 1.4), 0.0);
    }

    #[test]
    fn kare_cizimi() {
        let mut l = Lol::bos();
        l.yeni_veri(Veri::coz(&ornek()).unwrap());
        let taban = vec![0u8; 432];
        let k = l.kare(&taban, 0.0).unwrap();
        // can %25: F1-F3 dolu, F4 sönük.
        assert_ne!(cizim::al(&k, 1), [0, 0, 0]);
        assert_eq!(cizim::al(&k, 4), [0, 0, 0]);
        // mana %50: numpad alttan 2.5 satır.
        assert_eq!(cizim::al(&k, 118), [0, 90, 255]);
        assert_eq!(cizim::al(&k, 37), [0, 0, 0]);
    }
}
