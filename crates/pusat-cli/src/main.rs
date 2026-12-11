//! Pusat K3 Pro komut satırı test aracı. Okuma + M1-M4 renk setlerine yazma.
//! Ayrıca QMK yükleme ve stoka dönüş için korumalı bootloader komutları (`pusat_cli::bootloader`, sadece bu
//! pakette).

mod qmk;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use pusat_cli::bootloader;
use pusat_core::cihaz::{ORIJINAL_PROGRAM, orijinal_program_acik};
use pusat_core::{Alan, HidApi, Klavye, Yon, koleksiyonlari_listele, led, tus};

#[derive(Parser)]
#[command(name = "pusat", about = "Pusat K3 Pro test aracı")]
struct Arg {
    /// Gönderilen ve gelen her paketi göster
    #[arg(long, global = true)]
    ham: bool,

    /// Okumaları orijinal program gibi 0x01 … 0x02 ile sar
    #[arg(long, global = true)]
    sarili: bool,

    #[command(subcommand)]
    komut: Altkomut,
}

#[derive(Subcommand)]
enum Altkomut {
    /// Klavyenin HID koleksiyonlarını listele (klavyeye hiçbir şey göndermez)
    Liste,
    /// 0x03: yetenekleri oku
    Yetenek,
    /// 0x05: ayar alanını oku (orijinal programın okuduğu 3 parça: 0x00, 0x2a, 0x54)
    Ayar,
    /// 0x10: tuş başına renk setini oku (M1-M4)
    Renk {
        /// Hangi M tuşu (1-4). Adres: 0x200 × (M − 1)
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(1..=4))]
        m: u8,
        /// Dört seti de sırayla oku
        #[arg(long)]
        hepsi: bool,
    },
    /// 0x05: bir profilin tuş tablosunu ızgara olarak göster
    Tuslar {
        /// Profil (1-3)
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(1..=3))]
        profil: u8,
    },
    /// YAZMA (0x11): bir M setinde tek tuşun rengini değiştir. Önce setin tamamını yedekler.
    TusRenk {
        /// Hangi M tuşu (1-4)
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=4))]
        m: u8,
        /// LED no (satır × 20 + sütun; `pusat tuslar` ızgarası)
        #[arg(long, value_parser = clap::value_parser!(u16).range(0..144))]
        led: u16,
        /// Renk, RRGGBB (ör. 0000ff)
        #[arg(long, value_parser = renk_coz)]
        renk: Renk,
        /// DENEY: 0x02 (bitir) gönderme. Kalıcı kaydın hangi adımda olduğunu bulmak için
        #[arg(long)]
        bitirme: bool,
    },
    /// YAZMA (0x11): bir M setini yedek dosyasından (432 bayt) geri yükle
    SetGeriYukle {
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=4))]
        m: u8,
        #[arg(long)]
        dosya: std::path::PathBuf,
    },
    /// Bir alanın ham dökümü (sadece okuma: 0x05 ya da 0x10). Klavye hata verirse durur.
    Dok {
        /// ayar (0x05) ya da renk (0x10)
        #[arg(value_enum)]
        alan: DokAlan,
        /// Başlangıç adresi (0x ile onaltılık da olur)
        #[arg(long, default_value = "0", value_parser = sayi)]
        bas: u16,
        /// Okunacak bayt sayısı
        #[arg(long, value_parser = sayi)]
        uzunluk: u16,
        /// Ham baytları bu dosyaya da yaz
        #[arg(long)]
        dosya: Option<std::path::PathBuf>,
    },
    /// Yol 2: ROM bootloader'a gir, bilgi oku, imaj yükle, dön. Sadece klavye başındayken.
    #[command(subcommand)]
    Bootloader(BootIslem),
    /// Yol 2: QMK canlı modu (raw HID). Sadece RAM'e renk yazar, flash'a dokunmaz.
    #[command(subcommand)]
    Qmk(QmkIslem),
}

#[derive(Subcommand)]
enum QmkIslem {
    /// Canlı mod protokolünü sor (sürüm, LED sayısı)
    Merhaba,
    /// Verilen LED'leri yak, kalanları söndür (eşleme için). Süre dolunca efekt geri gelir.
    Goster {
        /// LED=RRGGBB, virgülle: 126=ff0000,127=00ff00
        #[arg(long, value_delimiter = ',', value_parser = qmk::led_renk_coz)]
        led: Vec<qmk::LedRenk>,
        /// Kaç saniye açık kalsın
        #[arg(long, default_value_t = 60)]
        sure: u64,
    },
    /// Canlı modu hemen kapat
    Kapat,
}

#[derive(Subcommand)]
enum BootIslem {
    /// Yedek al (0x03 + 0x05 okuması), beklenen sağlama toplamını hesapla, onay kodu üret
    Hazirla,
    /// Stok firmware'i bootloader'a geçir (feature report, arayüz 0). Flash'a yazmaz.
    Gonder {
        /// `hazirla`nın verdiği tek kullanımlık kod (5 dk geçerli)
        #[arg(long)]
        kod: u32,
    },
    /// Bootloader'dan çip, kod güvenliği ve sağlama toplamını oku (sadece okur)
    Bilgi,
    /// Bootloader'dan kullanıcı moduna dön (stok ya da yeni yazılan QMK). Doğrulanmamış yazmadan sonra reddeder.
    Cik {
        /// Son yazma doğrulanmadıysa bile çık (sadece durum kesin biliniyorsa)
        #[arg(long)]
        yine_de: bool,
    },
    /// FLASH'A YAZAR. Kodsuz: imajı denetler, onay kodu verir (klavyeye bir şey göndermez). Kodlu: yazar.
    Yukle {
        /// Stok imajı: fabrika kodu + en son ön test yedeğinin ayarları
        #[arg(long, conflicts_with = "dosya")]
        stok: bool,
        /// QMK imajı (sadece re/yol2/derleme/*.bin)
        #[arg(long)]
        dosya: Option<std::path::PathBuf>,
        /// QMK'dan stoka dönüş: klavyedeki içeriğin stok imajla aynı olması beklenmez
        #[arg(long, requires = "stok")]
        donus: bool,
        /// Kodsuz `yukle`nin verdiği tek kullanımlık kod
        #[arg(long)]
        kod: Option<u32>,
    },
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum DokAlan {
    Ayar,
    Renk,
}

#[derive(Clone, Copy)]
struct Renk([u8; 3]);

fn renk_coz(s: &str) -> Result<Renk, String> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return Err("RRGGBB biçiminde 6 onaltılık hane olmalı".into());
    }
    let b = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| format!("{s}: {e}"));
    Ok(Renk([b(0)?, b(2)?, b(4)?]))
}

fn sayi(s: &str) -> Result<u16, String> {
    let s = s.trim();
    let sonuc = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u16::from_str_radix(h, 16),
        None => s.parse(),
    };
    sonuc.map_err(|e| format!("{s}: {e}"))
}

fn main() -> ExitCode {
    let arg = Arg::parse();
    match calistir(&arg) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("HATA: {e}");
            ExitCode::FAILURE
        }
    }
}

fn calistir(arg: &Arg) -> Result<(), Box<dyn std::error::Error>> {
    let mut api = HidApi::new()?;

    if let Altkomut::Qmk(islem) = &arg.komut {
        return match islem {
            QmkIslem::Merhaba => qmk::merhaba(&api, arg.ham),
            QmkIslem::Goster { led, sure } => qmk::goster(&api, led, *sure, arg.ham),
            QmkIslem::Kapat => qmk::kapat(&api, arg.ham),
        };
    }
    if let Altkomut::Bootloader(islem) = &arg.komut {
        return match islem {
            BootIslem::Hazirla => bootloader::hazirla(&api, |api| {
                let mut k = Klavye::ac(api)?;
                if arg.ham {
                    ham_izle(&mut k);
                }
                Ok(k)
            }),
            BootIslem::Gonder { kod } => bootloader::gonder(&mut api, *kod, arg.ham),
            BootIslem::Bilgi => bootloader::bilgi(&api, arg.ham),
            BootIslem::Cik { yine_de } => bootloader::cik(&mut api, *yine_de, arg.ham),
            BootIslem::Yukle { stok, dosya, donus, kod } => {
                bootloader::yukle(&api, *stok, dosya.as_deref(), *donus, *kod, arg.ham)
            }
        };
    }

    if let Altkomut::Liste = arg.komut {
        let liste = koleksiyonlari_listele(&api);
        if liste.is_empty() {
            println!("0C45:5004 bulunamadı.");
        }
        for k in liste {
            println!(
                "arayüz {}  UsagePage {:#06x}  Usage {:#06x}  {}\n    {}",
                k.arayuz,
                k.kullanim_sayfasi,
                k.kullanim,
                k.urun.unwrap_or_default(),
                k.yol
            );
        }
        return Ok(());
    }

    if orijinal_program_acik() {
        return Err(format!("orijinal program ({ORIJINAL_PROGRAM}) açık. Önce onu kapat (sistem tepsisinden de).").into());
    }

    let mut klavye = Klavye::ac(&api)?;
    if arg.ham {
        ham_izle(&mut klavye);
    }

    match &arg.komut {
        Altkomut::TusRenk { m, led: no, renk, bitirme } => return tus_renk_yaz(&klavye, *m, *no, *renk, *bitirme),
        Altkomut::SetGeriYukle { m, dosya } => return set_geri_yukle(&klavye, *m, dosya),
        _ => {}
    }

    let oku = |k: &Klavye| -> Result<(), pusat_core::Hata> {
        match &arg.komut {
            Altkomut::Liste | Altkomut::TusRenk { .. } | Altkomut::SetGeriYukle { .. } | Altkomut::Bootloader(_) | Altkomut::Qmk(_) => {
                unreachable!()
            }
            Altkomut::Yetenek => yetenek_yaz(&k.yetenekleri_oku()?),
            Altkomut::Ayar => ayar_yaz(k)?,
            Altkomut::Renk { m, hepsi } => {
                let adlar = tus_tablosu(k, 1).ok();
                let setler: Vec<u8> = if *hepsi { (1..=4).collect() } else { vec![*m] };
                for s in setler {
                    renk_yaz(k, s, adlar.as_deref())?;
                }
            }
            Altkomut::Tuslar { profil } => {
                let t = tus_tablosu(k, *profil)?;
                println!("Profil {profil} tuş tablosu (adres 0x{:03x}); hücre = LED no:", tus::tablo_adresi(*profil));
                print!("{:>6}", "");
                for c in 0..tus::SUTUN {
                    print!("{c:>11}");
                }
                println!();
                for r in 0..tus::SATIR {
                    print!("{:>6}", r * led::SATIR_GENISLIGI);
                    for c in 0..tus::SUTUN {
                        print!("{:>11}", t[r * led::SATIR_GENISLIGI + c].ad());
                    }
                    println!();
                }
            }
            Altkomut::Dok { alan, bas, uzunluk, dosya } => {
                let a = match alan {
                    DokAlan::Ayar => Alan::Ayar,
                    DokAlan::Renk => Alan::Renk,
                };
                let (veri, hata) = k.alan_oku(a, *bas, usize::from(*uzunluk));
                hex_dokum(*bas, &veri);
                println!("okunan: {} / {} bayt", veri.len(), uzunluk);
                if let Some(e) = hata {
                    println!("durdu: 0x{:04x} adresinde {e}", usize::from(*bas) + veri.len());
                }
                if let Some(yol) = dosya
                    && let Err(e) = std::fs::write(yol, &veri)
                {
                    eprintln!("dosyaya yazılamadı: {e}");
                }
            }
        }
        Ok(())
    };

    if arg.sarili { klavye.sarili(oku)? } else { oku(&klavye)? }
    Ok(())
}

fn ham_izle(k: &mut Klavye) {
    k.izle(ham_izleyici());
}

/// `--ham`: her paketi stderr'e yazar.
fn ham_izleyici() -> pusat_core::cihaz::Izleyici {
    Box::new(|yon, p| {
        let ok = match yon {
            Yon::Giden => "→",
            Yon::Gelen => "←",
            Yon::Atlanan => "· atlandı",
        };
        eprintln!("{ok} {}", hex_kisa(p));
    })
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ")
}

/// Sondaki sıfırları "(+N x 00)" diye kısaltır.
fn hex_kisa(b: &[u8]) -> String {
    let son = b.iter().rposition(|&x| x != 0).map_or(0, |i| i + 1);
    if son == b.len() {
        hex(b)
    } else {
        format!("{}  (+{} x 00)", hex(&b[..son]), b.len() - son)
    }
}

fn efekt_adi(n: u8) -> &'static str {
    match n {
        0x06 => "statik (Normal açık)",
        0x14 => "tuş başına renk (Sahil / M1)",
        _ => "?",
    }
}

fn yetenek_yaz(v: &[u8]) {
    println!("Yetenekler ({} bayt):\n  {}", v.len(), hex(v));
    if v.len() >= 2 {
        println!("  imza: {:02x} {:02x}", v[0], v[1]);
    }
    if v.len() > 16 {
        let efektler: Vec<String> = v[16..].iter().take_while(|&&b| b != 0).map(|b| format!("{b:02x}")).collect();
        println!("  efekt listesi ({}): {}", efektler.len(), efektler.join(" "));
    }
}

fn ayar_yaz(k: &Klavye) -> Result<(), pusat_core::Hata> {
    // Orijinal programın okuduğu parçaların aynısı.
    let parcalar = [(0x00u16, 0x38u8), (0x2a, 0x38), (0x54, 0x38)];
    let mut alan = vec![None::<u8>; 0x54 + 0x38];
    let mut tutarsiz = 0;
    for (adres, uzunluk) in parcalar {
        let v = k.ayar_oku(adres, uzunluk)?;
        println!("0x{adres:02x}: {}", hex_kisa(&v));
        for (i, &b) in v.iter().enumerate() {
            let yer = &mut alan[usize::from(adres) + i];
            if yer.is_some_and(|eski| eski != b) {
                tutarsiz += 1;
            }
            *yer = Some(b);
        }
    }
    if tutarsiz > 0 {
        println!("UYARI: üst üste binen parçalarda {tutarsiz} bayt farklı geldi");
    }
    let b = |i: usize| alan[i].unwrap_or(0);
    for p in 0..3 {
        let o = p * 0x2a;
        println!(
            "Profil {}: efekt {:02x} {}, parlaklık {}, hız {}, yön {}, renk türü {:02x}, renk {:02x} {:02x} {:02x}",
            p + 1,
            b(o),
            efekt_adi(b(o)),
            b(o + 1),
            b(o + 2),
            b(o + 3),
            b(o + 4),
            b(o + 5),
            b(o + 6),
            b(o + 7)
        );
    }
    let tuslar: Vec<u8> = (0x80..0x8c).map(b).collect();
    println!("0x80- (tuş atama tablosu?): {}", hex(&tuslar));
    Ok(())
}

/// 16 bayt bir satır. `hexdump` gibi: bir öncekiyle aynı olan satırlar tek bir "*" olur.
fn hex_dokum(bas: u16, veri: &[u8]) {
    let mut onceki: Option<&[u8]> = None;
    let mut yildiz = false;
    for (i, satir) in veri.chunks(16).enumerate() {
        if onceki == Some(satir) {
            if !yildiz {
                println!("*");
                yildiz = true;
            }
            continue;
        }
        onceki = Some(satir);
        yildiz = false;
        let asc: String = satir.iter().map(|&b| if b.is_ascii_graphic() { b as char } else { '.' }).collect();
        println!("{:04x}: {:<47}  {asc}", usize::from(bas) + i * 16, hex(satir));
    }
    println!("{:04x}: (son)", usize::from(bas) + veri.len());
}

/// Setin tamamını `re/okumalar/yedek_M<m>_<zaman>.bin` dosyasına yedekler, yolunu döndürür.
fn seti_yedekle(k: &Klavye, m: u8) -> Result<(Vec<u8>, std::path::PathBuf), Box<dyn std::error::Error>> {
    let set = k.renk_oku(led::set_adresi(m), led::TAMPON_BOYU)?;
    if set.len() != led::TAMPON_BOYU {
        return Err("set eksik okundu, yazma yapılmadı".into());
    }
    let zaman = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    let klasor = std::path::Path::new("re").join("okumalar");
    std::fs::create_dir_all(&klasor)?;
    let yol = klasor.join(format!("yedek_M{m}_{zaman}.bin"));
    std::fs::write(&yol, &set)?;
    Ok((set, yol))
}

fn tus_renk_yaz(k: &Klavye, m: u8, no: u16, renk: Renk, bitirme: bool) -> Result<(), Box<dyn std::error::Error>> {
    let (set, yedek) = seti_yedekle(k, m)?;
    println!("M{m} yedeklendi: {}", yedek.display());
    let i = usize::from(no) * 3;
    let ad = tus_tablosu(k, 1).ok().and_then(|t| t.get(usize::from(no)).map(tus::Tus::ad)).unwrap_or_default();
    println!("LED {no} ({ad}) şu an: {}", hex(&set[i..i + 3]));

    let adres = led::set_adresi(m) + no * 3;
    if bitirme {
        k.baslat()?;
        k.renk_yaz(adres, &renk.0)?;
        println!("yazıldı (0x02 GÖNDERİLMEDİ): 0x{adres:03x} ← {}", hex(&renk.0));
    } else {
        k.sarili(|k| k.renk_yaz(adres, &renk.0))?;
        println!("yazıldı: 0x{adres:03x} ← {}", hex(&renk.0));
    }

    let geri = k.renk_oku(adres, 3)?;
    println!("geri okunan (0x10): {} {}", hex(&geri), if geri == renk.0 { "✓" } else { "✗ FARKLI" });
    let (kopya, _) = k.alan_oku(Alan::Ayar, 0x680 + adres, 3);
    println!("ayar alanındaki kopya (0x05 @ 0x{:03x}): {}", 0x680 + adres, hex(&kopya));
    let sonra = k.renk_oku(led::set_adresi(m), led::TAMPON_BOYU)?;
    let degisen: Vec<usize> = (0..led::LED_SAYISI).filter(|&j| sonra[j * 3..j * 3 + 3] != set[j * 3..j * 3 + 3]).collect();
    println!("M{m}'de değişen LED'ler: {degisen:?}");
    Ok(())
}

fn set_geri_yukle(k: &Klavye, m: u8, dosya: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let veri = std::fs::read(dosya)?;
    if veri.len() != led::TAMPON_BOYU {
        return Err(format!("yedek {} bayt, {} olmalı", veri.len(), led::TAMPON_BOYU).into());
    }
    let (_, yedek) = seti_yedekle(k, m)?;
    println!("M{m}'nin şimdiki hali de yedeklendi: {}", yedek.display());
    k.sarili(|k| k.renk_yaz(led::set_adresi(m), &veri))?;
    let sonra = k.renk_oku(led::set_adresi(m), led::TAMPON_BOYU)?;
    println!("geri yüklendi: {}", if sonra == veri { "✓ birebir aynı" } else { "✗ FARKLI" });
    Ok(())
}

fn tus_tablosu(k: &Klavye, profil: u8) -> Result<Vec<tus::Tus>, pusat_core::Hata> {
    let (v, hata) = k.alan_oku(Alan::Ayar, tus::tablo_adresi(profil), tus::TABLO_BOYU);
    match hata {
        Some(e) => Err(e),
        None => Ok(tus::tablo_coz(&v)),
    }
}

fn renk_yaz(k: &Klavye, m: u8, adlar: Option<&[tus::Tus]>) -> Result<(), pusat_core::Hata> {
    let adres = led::set_adresi(m);
    println!("M{m} (adres 0x{adres:03x}, {} bayt):", led::TAMPON_BOYU);
    let v = match k.renk_oku(adres, led::TAMPON_BOYU) {
        Ok(v) => v,
        Err(e) => {
            println!("  okunamadı: {e}");
            return Ok(());
        }
    };
    let mut yanan = 0;
    for (i, c) in v.chunks(3).enumerate() {
        if c.iter().any(|&x| x != 0) {
            yanan += 1;
            let (s, st) = led::konum(i);
            let ad = match adlar.and_then(|a| a.get(i)) {
                Some(t) => t.ad(),
                None => led::ad(i).unwrap_or("").to_owned(),
            };
            println!("  LED {i:3} (satır {s}, sütun {st:2}) {ad:10} {}", hex(c));
        }
    }
    println!("  yanan LED: {yanan} / {}", led::LED_SAYISI);
    Ok(())
}
