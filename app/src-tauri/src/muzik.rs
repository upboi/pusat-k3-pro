//! MR: müzik. Bilgisayardan çıkan ses (varsayılan çıkış aygıtı, WASAPI loopback; mikrofon değil) sadece MR
//! seçiliyken dinlenir. Ses yokken kare üretilmez: klavye MR'ın kayıtlı tasarımını gösterir.
//!
//! - Tuşlar: spektrum çubukları (40 Hz - 16 kHz, logaritmik), aşağıdan yukarı. Stil 0: bas solda, renk
//!   soldan sağa gökkuşağı. Stil 1: bas ortada, iki yana aynalı, renk yüksekliğe göre (yeşil → kırmızı).
//! - Yan şeritler: genel ses seviyesi, önden arkaya.
//! - Üst şerit (G1-G5, Rec): bas vuruşları.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::cizim;
use crate::yerlesim::{self, KONUM, SAG_SERIT, SOL_SERIT, UST_G};

const N: usize = 2048;
const BANT: usize = 23; // x: 0..22.5, birer tuş genişliği
/// Klavyenin yatay ortası (stil 1).
const ORTA: f32 = 11.25;
const EN_ALT_HZ: f32 = 40.0;
const EN_UST_HZ: f32 = 16_000.0;
/// Bu kadar ses gelmezse sessiz sayılır (WASAPI sessizlikte hiç paket göndermez).
const SESSIZLIK: Duration = Duration::from_millis(1500);
const ESIK: f32 = 1e-4;

struct Ortak {
    ornek: Mutex<VecDeque<f32>>,
    hiz: AtomicU32,
    son_paket: Mutex<Option<Instant>>,
    hata: AtomicBool,
}

struct Yakalama {
    ortak: Arc<Ortak>,
    dur: mpsc::Sender<()>,
    kol: JoinHandle<()>,
    aygit: String,
}

impl Yakalama {
    fn baslat() -> Result<Yakalama, String> {
        let ortak = Arc::new(Ortak {
            ornek: Mutex::new(VecDeque::with_capacity(2 * N)),
            hiz: AtomicU32::new(48_000),
            son_paket: Mutex::new(None),
            hata: AtomicBool::new(false),
        });
        let (dur, dur_alici) = mpsc::channel();
        let (hazir_gonder, hazir) = mpsc::channel();
        let o = ortak.clone();
        let kol = std::thread::Builder::new()
            .name("muzik".into())
            .spawn(move || {
                // cpal akışı bu iş parçacığında yaşar (Send olmayabilir).
                match akis_ac(&o) {
                    Ok((akis, aygit)) => {
                        let _ = hazir_gonder.send(Ok(aygit));
                        while !o.hata.load(Ordering::Relaxed) {
                            match dur_alici.recv_timeout(Duration::from_millis(500)) {
                                Err(mpsc::RecvTimeoutError::Timeout) => {}
                                _ => break,
                            }
                        }
                        drop(akis);
                    }
                    Err(e) => {
                        let _ = hazir_gonder.send(Err(e));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let aygit = hazir.recv().map_err(|_| "ses dinleme başlamadı".to_string())??;
        Ok(Yakalama { ortak, dur, kol, aygit })
    }

    fn durdur(self) {
        let _ = self.dur.send(());
        let _ = self.kol.join();
    }
}

fn aygit_adi() -> Option<String> {
    cpal::default_host().default_output_device().and_then(|d| d.name().ok())
}

fn akis_ac(o: &Arc<Ortak>) -> Result<(cpal::Stream, String), String> {
    let aygit = cpal::default_host().default_output_device().ok_or("ses çıkış aygıtı yok")?;
    let ad = aygit.name().unwrap_or_default();
    let ayar = aygit.default_output_config().map_err(|e| e.to_string())?;
    if ayar.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("desteklenmeyen ses biçimi: {:?}", ayar.sample_format()));
    }
    let kanal = ayar.channels().max(1) as usize;
    o.hiz.store(ayar.sample_rate().0, Ordering::Relaxed);
    let (veri_o, hata_o) = (o.clone(), o.clone());
    // Çıkış aygıtında giriş akışı = WASAPI loopback (çalan sesin kopyası).
    let akis = aygit
        .build_input_stream(
            &ayar.config(),
            move |veri: &[f32], _: &cpal::InputCallbackInfo| {
                let mut t = veri_o.ornek.lock().unwrap_or_else(|e| e.into_inner());
                for kare in veri.chunks(kanal) {
                    t.push_back(kare.iter().sum::<f32>() / kanal as f32);
                }
                let fazla = t.len().saturating_sub(2 * N);
                t.drain(..fazla);
                drop(t);
                *veri_o.son_paket.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            },
            move |_| hata_o.hata.store(true, Ordering::Relaxed),
            None,
        )
        .map_err(|e| e.to_string())?;
    akis.play().map_err(|e| e.to_string())?;
    Ok((akis, ad))
}

pub struct Muzik {
    yakalama: Option<Yakalama>,
    son_deneme: Option<Instant>,
    son_aygit_bakisi: Instant,
    bant: [f32; BANT],
    tepe: f32,
    vu: f32,
    vu_tepe: f32,
    pencere: Vec<f32>,
}

impl Muzik {
    pub fn yeni() -> Muzik {
        let pencere = (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos()).collect();
        Muzik {
            yakalama: None,
            son_deneme: None,
            son_aygit_bakisi: Instant::now(),
            bant: [0.0; BANT],
            tepe: 1e-3,
            vu: 0.0,
            vu_tepe: 1e-3,
            pencere,
        }
    }

    /// Sadece `acik`ken dinler. Akış düşerse ya da varsayılan çıkış aygıtı değişirse yeniden açar.
    pub fn dinle(&mut self, acik: bool) {
        if !acik {
            if let Some(y) = self.yakalama.take() {
                y.durdur();
            }
            return;
        }
        let aygit_degisti = self.son_aygit_bakisi.elapsed() > Duration::from_secs(3) && {
            self.son_aygit_bakisi = Instant::now();
            self.yakalama.as_ref().is_some_and(|y| aygit_adi().is_some_and(|a| a != y.aygit))
        };
        if (aygit_degisti || self.yakalama.as_ref().is_some_and(|y| y.kol.is_finished()))
            && let Some(y) = self.yakalama.take()
        {
            y.durdur();
        }
        if self.yakalama.is_none() && self.son_deneme.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.son_deneme = Some(Instant::now());
            self.yakalama = Yakalama::baslat().ok();
        }
    }

    /// MR tasarımının yerine spektrum. Ses yoksa `None`.
    pub fn kare(&mut self, taban: &[u8], stil: u8) -> Option<Vec<u8>> {
        let y = self.yakalama.as_ref()?;
        let taze = y.ortak.son_paket.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < SESSIZLIK);
        if !taze {
            return None;
        }
        let hiz = y.ortak.hiz.load(Ordering::Relaxed) as f32;
        let mut re = vec![0.0f32; N];
        {
            // En yeni N örnek, sona hizalı (azsa baş sıfır kalır).
            let t = y.ortak.ornek.lock().unwrap_or_else(|e| e.into_inner());
            for (i, s) in t.iter().rev().take(N).enumerate() {
                re[N - 1 - i] = *s;
            }
        }
        let rms = (re.iter().map(|x| x * x).sum::<f32>() / N as f32).sqrt();
        if rms < ESIK {
            return None;
        }
        for (x, w) in re.iter_mut().zip(&self.pencere) {
            *x *= w;
        }
        let mut im = vec![0.0f32; N];
        fft(&mut re, &mut im);
        let genlik: Vec<f32> = (0..N / 2).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).collect();

        let mut yeni = [0.0f32; BANT];
        for (b, deger) in yeni.iter_mut().enumerate() {
            let f0 = EN_ALT_HZ * (EN_UST_HZ / EN_ALT_HZ).powf(b as f32 / BANT as f32);
            let f1 = EN_ALT_HZ * (EN_UST_HZ / EN_ALT_HZ).powf((b + 1) as f32 / BANT as f32);
            let i0 = ((f0 * N as f32 / hiz) as usize).clamp(1, N / 2 - 1);
            let i1 = ((f1 * N as f32 / hiz) as usize).clamp(i0 + 1, N / 2);
            let m = genlik[i0..i1].iter().cloned().fold(0.0, f32::max);
            // Tizde enerji azalır: kabaca dengele.
            *deger = m.sqrt() * (1.0 + b as f32 * 0.12);
        }
        let en_buyuk = yeni.iter().cloned().fold(0.0, f32::max);
        self.tepe = (self.tepe * 0.996).max(en_buyuk).max(1e-3);
        for (eski, yeni) in self.bant.iter_mut().zip(yeni) {
            let s = yeni / self.tepe;
            *eski = if s > *eski { s * 0.7 + *eski * 0.3 } else { *eski * 0.86 + s * 0.14 };
        }
        self.vu_tepe = (self.vu_tepe * 0.997).max(rms).max(1e-3);
        let vu = rms / self.vu_tepe;
        self.vu = if vu > self.vu { vu } else { self.vu * 0.9 + vu * 0.1 };

        let mut k = cizim::taban(taban);
        for &(led, x, y) in KONUM {
            if !yerlesim::tus_mu(led) {
                continue;
            }
            let yukseklik = 5.75 - y; // alt satır 0, F satırı 5.25
            let (konum, ton) = if stil == 1 {
                ((x - ORTA).abs() / ORTA, 120.0 - 120.0 * yukseklik / 5.25)
            } else {
                (x / 22.5, x / 22.5 * 300.0)
            };
            let b = ((konum * BANT as f32) as usize).min(BANT - 1);
            let dolu = (self.bant[b] * 6.2 - yukseklik).clamp(0.0, 1.0);
            cizim::koy(&mut k, led, cizim::hsv(ton, 1.0, dolu));
        }
        for serit in [&SOL_SERIT, &SAG_SERIT] {
            let dolu = self.vu.clamp(0.0, 1.0) * serit.len() as f32;
            for (i, &led) in serit.iter().enumerate() {
                let renk = cizim::hsv(120.0 - 120.0 * i as f32 / 6.0, 1.0, 1.0);
                cizim::koy(&mut k, led, cizim::olcekle(renk, dolu - i as f32));
            }
        }
        let bas = self.bant[..3].iter().cloned().fold(0.0, f32::max);
        for &led in &UST_G {
            cizim::koy(&mut k, led, cizim::olcekle(cizim::BEYAZ, bas * bas));
        }
        Some(k)
    }
}

/// Yerinde, iki tabanlı FFT (uzunluk 2'nin kuvveti).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut boy = 2;
    while boy <= n {
        let aci = -std::f32::consts::TAU / boy as f32;
        let (wr, wi) = (aci.cos(), aci.sin());
        for bas in (0..n).step_by(boy) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..boy / 2 {
                let (a, b) = (bas + k, bas + k + boy / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let yeni_cr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = yeni_cr;
            }
        }
        boy <<= 1;
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn fft_tek_ton() {
        let n = 1024;
        let mut re: Vec<f32> = (0..n).map(|i| (std::f32::consts::TAU * 64.0 * i as f32 / n as f32).sin()).collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);
        let g: Vec<f32> = (0..n / 2).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).collect();
        let en = g.iter().cloned().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        assert_eq!(en.0, 64);
        assert!((en.1 - n as f32 / 2.0).abs() < 1.0);
    }
}
