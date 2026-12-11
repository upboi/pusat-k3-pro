"use strict";

// Ayarlar bölümü: M tuşlarının canlı kaynakları, LoL'a otomatik geçiş, müzik stili, bilgisayar kullanımını
// klavyeye bildirme (arka uç: app/src-tauri/src/ayarlar.rs, kaynak.rs). Değişiklik hemen kaydedilir ve
// geçerli olur.

const Ayar = (() => {
  const { invoke } = window.__TAURI__.core;
  const $ = (id) => document.getElementById(id);

  const KAYNAKLAR = [
    ["yok", "Yok (sadece tasarım)"],
    ["lol", "LoL maçı"],
    ["muzik", "Müzik"],
  ];
  const ACIKLAMA = {
    lol: "LoL: maçta F1-F12 can (ölünce yeniden doğma sayacı), numpad mana, düşük canda boş tuşlar kırmızı nabız, seviye atlayınca Q W E R, kill ve takım hedeflerinde parlama, maç sonunda mavi / kırmızı.",
    muzik: "Müzik: bilgisayarda ses çalarken tuşlar spektrum, yan şeritler ses seviyesi, üst şerit bas vuruşları. Ses yokken bu tasarım görünür.",
  };
  const ADLAR = ["M1", "M2", "M3", "M4", "MR"];

  let a = null;

  async function kaydet() {
    try {
      await invoke("ayarlari_kaydet", { ayarlar: a });
      mesaj("Ayarlar kaydedildi.", "iyi");
    } catch (e) {
      mesaj(String(e), "hata");
    }
    ciz();
  }

  function kaynaklariCiz() {
    const kutu = $("ayar-kaynaklar");
    kutu.innerHTML = "";
    a.kaynaklar.forEach((k, i) => {
      const etiket = document.createElement("label");
      etiket.textContent = ADLAR[i];
      const s = document.createElement("select");
      s.setAttribute("aria-label", `${ADLAR[i]} kaynağı`);
      KAYNAKLAR.forEach(([deger, ad]) => s.add(new Option(ad, deger)));
      s.value = k;
      s.addEventListener("change", () => {
        a.kaynaklar[i] = s.value;
        kaydet();
      });
      kutu.append(etiket, s);
    });
  }

  function doldur() {
    kaynaklariCiz();
    $("ayar-lol-otomatik").checked = a.lol_otomatik;
    $("ayar-muzik-stili").value = String(a.muzik_stili);
    $("ayar-pc-aktif").checked = a.pc_aktif;
  }

  async function kur() {
    try {
      // Bu derlemede ek kaynak varsa (`ek-kaynak` özelliği) listeye eklenir.
      for (const [deger, ad, acik] of await invoke("ek_kaynaklar")) {
        KAYNAKLAR.push([deger, ad]);
        ACIKLAMA[deger] = acik;
      }
      a = await invoke("ayarlari_oku");
    } catch (e) {
      mesaj(String(e), "hata");
      return;
    }
    doldur();
    $("ayar-lol-otomatik").addEventListener("change", (e) => {
      a.lol_otomatik = e.target.checked;
      kaydet();
    });
    $("ayar-muzik-stili").addEventListener("change", (e) => {
      a.muzik_stili = Number(e.target.value);
      kaydet();
    });
    $("ayar-pc-aktif").addEventListener("change", (e) => {
      a.pc_aktif = e.target.checked;
      kaydet();
    });
  }

  /** Işık bölümündeki not: seçili M'nin kaynağı ne yapar. */
  function aciklama(m) {
    const k = a && a.kaynaklar[m - 1];
    return k && ACIKLAMA[k] ? `${ADLAR[m - 1]} · ${ACIKLAMA[k]}` : "";
  }

  return { kur, aciklama };
})();
