//! Arka planda çalışma: sistem tepsisi simgesi, kapatınca tepsiye inme, Windows açılınca başlama.
//!
//! - Pencereyi kapatmak programı kapatmaz, pencere gizlenir (canlı kaynaklar çalışmayı sürdürür).
//!   Programdan tepsi menüsündeki "Çık" ile çıkılır.
//! - `--arka` ile başlatılınca pencere hiç açılmaz (Windows açılışı).
//! - İkinci kopya açılmaz: var olanın penceresi öne gelir.
//! - Pencere gizlenince / açılınca ön yüze `pencere` olayı gider (`true` = açık).

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager, Window, WindowEvent};

const PENCERE: &str = "main";
const ARKA: &str = "--arka";
/// `HKCU\...\Run` altındaki değerin adı.
const ACILIS_ADI: &str = "Pusat K3";
const ACILIS_ANAHTARI: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn kur(app: &mut App) -> tauri::Result<()> {
    let ac = MenuItem::with_id(app, "ac", "Aç", true, None::<&str>)?;
    let cik = MenuItem::with_id(app, "cik", "Çık", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&ac, &cik])?;

    let mut tepsi = TrayIconBuilder::with_id("tepsi")
        .tooltip("Pusat K3")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, olay| match olay.id().as_ref() {
            "ac" => goster(app),
            "cik" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tepsi, olay| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = olay
            {
                goster(tepsi.app_handle());
            }
        });
    if let Some(simge) = app.default_window_icon() {
        tepsi = tepsi.icon(simge.clone());
    }
    tepsi.build(app)?;

    if !std::env::args().any(|a| a == ARKA) {
        goster(app.handle());
    }
    Ok(())
}

/// Pencereyi açar ve öne getirir.
pub fn goster(app: &AppHandle) {
    if let Some(p) = app.get_webview_window(PENCERE) {
        let _ = p.unminimize();
        let _ = p.show();
        let _ = p.set_focus();
        let _ = app.emit("pencere", true);
    }
}

/// Program zaten çalışırken yeniden başlatıldı.
pub fn ikinci_kopya(app: &AppHandle, argumanlar: &[String]) {
    if !argumanlar.iter().any(|a| a == ARKA) {
        goster(app);
    }
}

/// Kapatma düğmesi programı kapatmaz, pencereyi gizler.
pub fn pencere_olayi(pencere: &Window, olay: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = olay
        && pencere.label() == PENCERE
    {
        api.prevent_close();
        let _ = pencere.hide();
        let _ = pencere.emit("pencere", false);
    }
}

fn acilis_komutu() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("programın yolu bulunamadı: {e}"))?;
    Ok(format!("\"{}\" {ARKA}", exe.display()))
}

fn run_anahtari(yazma: bool) -> Result<winreg::RegKey, String> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    let izin = if yazma { KEY_READ | KEY_WRITE } else { KEY_READ };
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(ACILIS_ANAHTARI, izin)
        .map_err(|e| format!("başlangıç ayarı açılamadı: {e}"))
}

/// Windows açılınca bu exe `--arka` ile başlıyor mu? (Kayıtlı yol bu exe değilse hayır.)
#[tauri::command]
pub fn acilis_durumu() -> Result<bool, String> {
    let kayitli: Option<String> = run_anahtari(false)?.get_value(ACILIS_ADI).ok();
    Ok(kayitli.as_deref() == Some(acilis_komutu()?.as_str()))
}

/// Sadece bu kullanıcının başlangıç listesine (`HKCU\...\Run`) yazar / oradan siler.
#[tauri::command]
pub fn acilis_ayarla(acik: bool) -> Result<(), String> {
    let anahtar = run_anahtari(true)?;
    if acik {
        anahtar
            .set_value(ACILIS_ADI, &acilis_komutu()?)
            .map_err(|e| format!("başlangıca eklenemedi: {e}"))
    } else {
        match anahtar.delete_value(ACILIS_ADI) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("başlangıçtan çıkarılamadı: {e}")),
            _ => Ok(()),
        }
    }
}
