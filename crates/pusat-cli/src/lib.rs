//! `pusat-cli` paketinin ortak kodu: komut satırı aracı (`pusat.exe`) ve QMK kurulum sihirbazı
//! (`qmk-kurulum.exe`). Bootloader'la konuşan kod sadece bu pakette; arayüz uygulaması bu pakete bağlı değil
//! (`docs/GUVENLIK.md`).

pub mod bootloader;
pub mod kurulum;
mod monster;
