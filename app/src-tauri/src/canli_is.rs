//! QMK (Yol 2) ile konuşma: canlı modu arka planda tutan iş parçacığı ve tek seferlik işler.
//!
//! Canlı mod: arayüz her değişiklikte bir kare gönderir; iş parçacığı en yenisini alır ve klavyeye sadece
//! değişen LED'leri yollar (`pusat_core::canli`). Boşta kalınca saniyede bir MERHABA ile canlı modu canlı
//! tutar; klavye bir sebeple canlı moddan çıkmışsa (zaman aşımı, başka araç) yeniden açar. Bunlar sadece
//! klavyenin RAM'ine gider. Program kapanınca canlı mod kapatılır; çökerse klavye zaman aşımında (3 sn)
//! kendi efektine döner.
//!
//! Tek seferlik işler ([`calistir`]: tasarımları okuma, klavyeye kaydetme): canlı mod açıksa aynı
//! bağlantıda, iş parçacığının sırasında çalışır (iki bağlantının cevapları karışmasın); kapalıysa kısa
//! ömürlü bir bağlantı açılır.

use std::sync::Mutex;
use std::sync::mpsc::{self, RecvTimeoutError, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pusat_core::canli::{self, Canli};
use pusat_core::{HidApi, Hata};

/// Program çökerse klavye bu kadar sonra kendi efektine döner.
const ZAMAN_ASIMI_MS: u32 = 3000;
/// Bu kadar paket gönderilmezse canlı mod yenilenir.
const TUT_ARALIGI: Duration = Duration::from_millis(1000);

/// Klavyenin canlı tamponunda olduğu bilinen kare. `None`: bilinmiyor (sonraki kare tamamen gönderilir).
pub type Tampon = Option<Vec<u8>>;

type Is = Box<dyn FnOnce(&Canli, &mut Tampon) + Send>;

enum Mesaj {
    Kare(Vec<u8>),
    Is(Is),
    Dur,
}

struct Calisan {
    kanal: mpsc::Sender<Mesaj>,
    kol: JoinHandle<()>,
}

static CALISAN: Mutex<Option<Calisan>> = Mutex::new(None);
/// Canlı modun başlatılması ve kısa ömürlü bağlantılar sırayla olsun diye.
static SIRA: Mutex<()> = Mutex::new(());
/// İş parçacığı kendiliğinden durduysa (klavye çıkarıldı vb.) sebebi; arayüz bir kez alır.
static SON_HATA: Mutex<Option<String>> = Mutex::new(None);

fn kilitle<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn kare_denetle(kare: &[u8]) -> Result<(), String> {
    if kare.len() < canli::KARE_BOYU {
        return Err(format!("kare en az {} bayt olmalı, gelen {}", canli::KARE_BOYU, kare.len()));
    }
    Ok(())
}

fn baglan() -> Result<Canli, String> {
    let api = HidApi::new().map_err(|e| format!("HID başlatılamadı: {e}"))?;
    let c = Canli::ac(&api).map_err(|e| e.to_string())?;
    c.uyumlu_mu().map_err(|e| e.to_string())?;
    Ok(c)
}

/// Canlı modu açar ve `kare`yi gösterir. Zaten açıksa önce kapatıp yeniden açar.
pub fn baslat(kare: Vec<u8>) -> Result<(), String> {
    kare_denetle(&kare)?;
    let _sira = kilitle(&SIRA);
    durdur();
    *kilitle(&SON_HATA) = None;
    let (kanal, alici) = mpsc::channel();
    let (hazir_gonder, hazir) = mpsc::channel();
    let kol = std::thread::Builder::new()
        .name("canli-mod".into())
        .spawn(move || calis(alici, hazir_gonder, kare))
        .map_err(|e| format!("canlı mod başlatılamadı: {e}"))?;
    match hazir.recv() {
        Ok(Ok(())) => {
            *kilitle(&CALISAN) = Some(Calisan { kanal, kol });
            Ok(())
        }
        Ok(Err(e)) => {
            let _ = kol.join();
            Err(e)
        }
        Err(_) => {
            let _ = kol.join();
            Err("canlı mod iş parçacığı beklenmedik şekilde bitti".into())
        }
    }
}

/// Yeni kare. İş parçacığı durmuşsa hata döner (sebebiyle).
pub fn kare(kare: Vec<u8>) -> Result<(), String> {
    kare_denetle(&kare)?;
    let c = kilitle(&CALISAN);
    if c.as_ref().is_some_and(|c| c.kanal.send(Mesaj::Kare(kare)).is_ok()) {
        Ok(())
    } else {
        Err(kilitle(&SON_HATA).take().unwrap_or_else(|| "canlı mod kapalı".into()))
    }
}

/// Klavyeyle tek seferlik bir iş. Canlı mod açıksa onun bağlantısında ve sırasında çalışır; değilse
/// kısa ömürlü bir bağlantı açılır (tampon bilinmiyor: `None`).
pub fn calistir<T: Send + 'static>(
    is: impl FnOnce(&Canli, &mut Tampon) -> Result<T, Hata> + Send + 'static,
) -> Result<T, String> {
    let _sira = kilitle(&SIRA);
    let (gonder, al) = mpsc::channel();
    let kutu: Is = Box::new(move |c, t| {
        let _ = gonder.send(is(c, t));
    });
    let gitti = {
        let c = kilitle(&CALISAN);
        match c.as_ref().filter(|c| !c.kol.is_finished()) {
            Some(c) => c.kanal.send(Mesaj::Is(kutu)).map_err(|mpsc::SendError(m)| m),
            None => Err(Mesaj::Is(kutu)),
        }
    };
    match gitti {
        Ok(()) => {}
        Err(Mesaj::Is(kutu)) => {
            let c = baglan()?;
            kutu(&c, &mut None);
        }
        Err(_) => unreachable!(),
    }
    al.recv().map_err(|_| "canlı mod iş sırasında durdu".to_string())?.map_err(|e| e.to_string())
}

/// Canlı modu kapatır (klavye hemen kendi efektine döner) ve iş parçacığını bekler.
pub fn durdur() {
    let c = kilitle(&CALISAN).take();
    if let Some(c) = c {
        let _ = c.kanal.send(Mesaj::Dur);
        let _ = c.kol.join();
    }
}

/// İş parçacığı çalışıyor mu (hata sebebine dokunmaz).
pub fn calisiyor() -> bool {
    kilitle(&CALISAN).as_ref().is_some_and(|c| !c.kol.is_finished())
}

/// Canlı mod çalışıyor mu? Çalışmıyorsa ve kendiliğinden durduysa sebebi (bir kez).
pub fn durum() -> (bool, Option<String>) {
    let mut c = kilitle(&CALISAN);
    let calisiyor = c.as_ref().is_some_and(|c| !c.kol.is_finished());
    if !calisiyor && let Some(c) = c.take() {
        let _ = c.kol.join();
    }
    (calisiyor, if calisiyor { None } else { kilitle(&SON_HATA).take() })
}

fn calis(alici: mpsc::Receiver<Mesaj>, hazir: mpsc::Sender<Result<(), String>>, ilk: Vec<u8>) {
    let c = match baglan().and_then(|c| c.baslat(ZAMAN_ASIMI_MS, &ilk).map(|()| c).map_err(|e| e.to_string())) {
        Ok(c) => {
            let _ = hazir.send(Ok(()));
            c
        }
        Err(e) => {
            let _ = hazir.send(Err(e));
            return;
        }
    };
    let sonuc = dongu(&c, &alici, ilk);
    // Hata olsa da kapatmayı dene; olmazsa klavye zaman aşımında zaten döner.
    let _ = c.kapat();
    if let Err(e) = sonuc {
        *kilitle(&SON_HATA) = Some(format!("Canlı mod durdu: {e}"));
    }
    // Kuyrukta bekleyen işler varsa düşer; gönderenleri "iş sırasında durdu" alır.
}

fn dongu(c: &Canli, alici: &mpsc::Receiver<Mesaj>, ilk: Vec<u8>) -> Result<(), Hata> {
    // Arayüzün göstermek istediği son kare ve klavyenin tamponunda olduğu bilinen.
    let mut istenen = ilk.clone();
    let mut tampon: Tampon = Some(ilk);
    let mut son_paket = Instant::now();
    let mut bekleyen: Option<Mesaj> = None;
    loop {
        let mesaj = match bekleyen.take() {
            Some(m) => Ok(m),
            None => alici.recv_timeout(TUT_ARALIGI.saturating_sub(son_paket.elapsed())),
        };
        match mesaj {
            Ok(Mesaj::Kare(mut yeni)) => {
                // Art arda biriken kareler atlanır, sadece en yenisi gösterilir. Araya giren iş sırasını korur.
                loop {
                    match alici.try_recv() {
                        Ok(Mesaj::Kare(k)) => yeni = k,
                        Ok(m) => {
                            bekleyen = Some(m);
                            break;
                        }
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => return Ok(()),
                    }
                }
                let gonderilen = match tampon.take() {
                    Some(t) => c.kare(&t, &yeni)?,
                    None => c.tam_kare(&yeni)?,
                };
                if gonderilen > 0 {
                    son_paket = Instant::now();
                }
                tampon = Some(yeni.clone());
                istenen = yeni;
            }
            Ok(Mesaj::Is(is)) => {
                is(c, &mut tampon);
                son_paket = Instant::now();
                // İş tamponu değiştirdiyse gösterilmesi gereken kareye geri dön.
                if tampon.as_deref() != Some(&istenen[..]) {
                    match tampon.take() {
                        Some(t) => c.kare(&t, &istenen)?,
                        None => c.tam_kare(&istenen)?,
                    };
                    tampon = Some(istenen.clone());
                }
            }
            Ok(Mesaj::Dur) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }
        if son_paket.elapsed() >= TUT_ARALIGI {
            // MERHABA zaman aşımını yeniler ve canlı modun hâlâ açık olup olmadığını söyler.
            if !c.merhaba()?.canli_acik {
                c.baslat(ZAMAN_ASIMI_MS, &istenen)?;
                tampon = Some(istenen.clone());
            }
            son_paket = Instant::now();
        }
    }
}
