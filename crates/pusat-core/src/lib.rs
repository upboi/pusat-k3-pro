//! Monster Pusat K3 Pro ile konuşan çekirdek.
//!
//! - Stok firmware (`0C45:5004`, Yol 1): `docs/PROTOKOL.md`. Okuma + M1-M4 renk setlerine yazma.
//! - QMK (`0C45:5104`, Yol 2): [`canli`] modu, `docs/CANLI_MOD.md`. Sadece RAM'e yazar.

pub mod canli;
pub mod cihaz;
pub mod hata;
pub mod led;
pub mod makro;
pub mod paket;
pub mod tus;

pub use cihaz::{Alan, Klavye, Yon, koleksiyonlari_listele};
pub use hata::Hata;
pub use hidapi::HidApi;
