use thiserror::Error;

#[derive(Debug, Error)]
pub enum Hata {
    #[error("HID hatası: {0}")]
    Hid(#[from] hidapi::HidError),

    #[error("klavye bulunamadı (0C45:5004, arayüz 1, UsagePage 0xFF1C)")]
    Bulunamadi,

    #[error("klavye {komut:#04x} komutuna {ms} ms içinde cevap vermedi")]
    ZamanAsimi { komut: u8, ms: i32 },

    #[error("klavye {komut:#04x} komutunu reddetti (hata kodu {kod:#04x})")]
    CihazHatasi { komut: u8, kod: u8 },

    #[error("bozuk cevap: {0}")]
    BozukCevap(&'static str),

    #[error("pakete en fazla 56 bayt veri sığar, istenen {0}")]
    VeriCokUzun(usize),

    #[error("paket eksik gönderildi ({0} bayt)")]
    EksikYazma(usize),

    #[error("bu yazmaya izin yok: {0}")]
    YasakYazma(&'static str),

    #[error("QMK canlı mod arayüzü bulunamadı (0C45:5104, UsagePage 0xFF60; keymap `pusat` yüklü mü?)")]
    QmkBulunamadi,

    #[error("klavyedeki canlı mod protokol {protokol} / {led} LED; bu program protokol 1+ / 140 LED bekliyor")]
    UyumsuzCanliMod { protokol: u8, led: u8 },

    #[error("klavyedeki firmware (protokol {0}) tasarım saklamayı bilmiyor; firmware güncellemesi gerekiyor")]
    TasarimDesteklenmiyor(u8),
}
