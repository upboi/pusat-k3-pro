"use strict";

// Efektler bölümü (QMK, protokol 2): klavyenin kendi efektleri, Türkçe ad ve açıklamayla.
// Efekt numarası = QMK'nin efekt sırasında keyboard.json'da açık olanların yeri (1 = düz renk).
// keyboard.json'daki efekt listesi değişirse bu liste de değişmeli; klavye efekt sayısını bildirir, tutmazsa
// adlar yerine numaralar gösterilir. Ayrıntı: docs/CANLI_MOD.md → Efektler.
// Ayarlar klavyenin RAM'inde değişir; klavye 3 sn boşta kalınca bir kez kaydeder (FN tuşları gibi).

const Efekt = (() => {
  const { invoke } = window.__TAURI__.core;
  const $ = (id) => document.getElementById(id);

  const GRUPLAR = [
    ["sabit", "Sabit"],
    ["gokkusagi", "Gökkuşağı, hareketli"],
    ["renk", "Seçili renkte, hareketli"],
    ["rastgele", "Rastgele"],
    ["tepki", "Tuşa basınca"],
  ];

  // Numara sırasıyla: [QMK adı, ad, açıklama, grup]
  const LISTE = [
    ["SOLID_COLOR", "Düz renk", "Bütün tuşlar tek renk, hareket yok. Rengi Renk ve Doygunluk belirler.", "sabit"],
    ["ALPHAS_MODS", "Harfler ve kontrol tuşları", "Harfler bir renk, Ctrl / Shift / Alt gibi tuşlar başka renk. Hız, iki renk arasındaki farkı ayarlar.", "sabit"],
    ["GRADIENT_UP_DOWN", "Renk geçişi, yukarıdan aşağı", "Sabit renk geçişi. Hız, geçişin genişliği.", "sabit"],
    ["GRADIENT_LEFT_RIGHT", "Sabit gökkuşağı", "Soldan sağa sabit renk geçişi, hareket etmez. Hız ortanın biraz üstündeyken tam bir gökkuşağı.", "sabit"],
    ["BREATHING", "Nefes", "Tek renk, yavaşça kararıp parlar.", "renk"],
    ["BAND_SAT", "Kayan bant (beyazlaşan)", "Renkli bir bant soldan sağa kayar, gerisi beyaza döner.", "renk"],
    ["BAND_VAL", "Kayan bant (kararan)", "Parlak bir bant soldan sağa kayar, gerisi kararır.", "renk"],
    ["BAND_SPIRAL_VAL", "Dönen spiral (kararan)", "Ortadan dönen parlak spiral, gerisi kararır.", "renk"],
    ["CYCLE_ALL", "Renk döngüsü", "Bütün klavye aynı renkte; renkler sırayla değişir.", "gokkusagi"],
    ["CYCLE_LEFT_RIGHT", "Gökkuşağı dalgası →", "Gökkuşağı soldan sağa akar. Klavyenin varsayılanı.", "gokkusagi"],
    ["CYCLE_UP_DOWN", "Gökkuşağı dalgası ↓", "Gökkuşağı yukarıdan aşağı akar.", "gokkusagi"],
    ["RAINBOW_MOVING_CHEVRON", "Gökkuşağı ok", "V şeklinde akan gökkuşağı.", "gokkusagi"],
    ["CYCLE_OUT_IN", "Gökkuşağı halkaları", "Halkalar kenarlardan ortaya akar.", "gokkusagi"],
    ["CYCLE_OUT_IN_DUAL", "Çift merkezli halkalar", "İki merkezden halkalar akar.", "gokkusagi"],
    ["CYCLE_PINWHEEL", "Fırıldak", "Ortada dönen gökkuşağı fırıldağı.", "gokkusagi"],
    ["CYCLE_SPIRAL", "Gökkuşağı spirali", "Ortadan dönen gökkuşağı spirali.", "gokkusagi"],
    ["DUAL_BEACON", "Fener (iki renk)", "Ortada dönen ışık; seçili renk ve karşıt rengi.", "renk"],
    ["RAINBOW_BEACON", "Fener (gökkuşağı)", "Ortada dönen gökkuşağı feneri.", "gokkusagi"],
    ["RAINBOW_PINWHEELS", "Çift fırıldak", "İki dönen gökkuşağı fırıldağı.", "gokkusagi"],
    ["FLOWER_BLOOMING", "Açan çiçek", "Ortadan iki yana açılan renk dalgaları.", "gokkusagi"],
    ["RAINDROPS", "Yağmur damlaları", "Tuşlar rastgele, seçili renge yakın renklere döner.", "rastgele"],
    ["JELLYBEAN_RAINDROPS", "Şeker yağmuru", "Tuşlar rastgele, her renkte yanar.", "rastgele"],
    ["HUE_BREATHING", "Renk nefesi", "Bütün klavye seçili rengin çevresinde yavaşça ton değiştirir.", "renk"],
    ["HUE_PENDULUM", "Renk sarkacı", "Tonlar soldan sağa sarkaç gibi gidip gelir.", "renk"],
    ["HUE_WAVE", "Renk dalgası", "Seçili rengin çevresinde soldan sağa dalga akar.", "renk"],
    ["PIXEL_RAIN", "Piksel yağmuru", "Rastgele tuşlar rastgele renklerde yanar.", "rastgele"],
    ["TYPING_HEATMAP", "Isı haritası", "Yazdıkça en çok basılan tuşlar kızarır, sonra soğur.", "tepki"],
    ["DIGITAL_RAIN", "Dijital yağmur", "Matrix filmindeki gibi yukarıdan aşağı düşen ışıklar.", "rastgele"],
    ["SOLID_REACTIVE_SIMPLE", "Basınca yan", "Klavye sönük; basılan tuş yanar, yavaşça söner.", "tepki"],
    ["SOLID_REACTIVE", "Basınca renk değiştir", "Klavye tek renk; basılan tuş başka renge döner, sonra geri gelir.", "tepki"],
    ["SOLID_REACTIVE_WIDE", "Halka", "Basılan tuşun çevresi yanar.", "tepki"],
    ["SOLID_REACTIVE_MULTIWIDE", "Halkalar", "Basılan her tuşun çevresi yanar (birden çok tuş).", "tepki"],
    ["SOLID_REACTIVE_CROSS", "Artı", "Basılan tuşun satırı ve sütunu yanar.", "tepki"],
    ["SOLID_REACTIVE_MULTICROSS", "Artılar", "Basılan her tuş için satır ve sütun yanar.", "tepki"],
    ["SOLID_REACTIVE_NEXUS", "Işın", "Basılan tuştan satır ve sütun boyunca ışınlar yayılır.", "tepki"],
    ["SOLID_REACTIVE_MULTINEXUS", "Işınlar", "Basılan her tuştan ışınlar yayılır.", "tepki"],
    ["SPLASH", "Sıçrama", "Basılan tuştan gökkuşağı halkası yayılır.", "tepki"],
    ["MULTISPLASH", "Sıçramalar", "Basılan her tuştan gökkuşağı halkası yayılır.", "tepki"],
    ["SOLID_SPLASH", "Sıçrama (tek renk)", "Basılan tuştan seçili renkte halka yayılır.", "tepki"],
    ["SOLID_MULTISPLASH", "Sıçramalar (tek renk)", "Basılan her tuştan seçili renkte halka yayılır.", "tepki"],
    ["STARLIGHT", "Yıldızlar", "Tuşlar rastgele, seçili renkte yanıp söner.", "renk"],
    ["STARLIGHT_DUAL_HUE", "Yıldızlar (iki ton)", "Yıldızlar, seçili renk ve yakın bir tonda.", "renk"],
    ["RIVERFLOW", "Nehir", "Seçili renk dalgalanarak akar.", "renk"],
  ];

  const YAN_MODLARI = ["Efekti izler", "Kapalı", "Sabit renk (efektin rengi)"];
  const ZAMANLAR = [5, 10, 15, 20, 30, 45, 60, 90, 120];

  const e = {
    destekli: false,
    durum: null, // { efekt, renk, doygunluk, parlaklik, hiz, isik_acik, yan_mod }
    sayi: 0,
    enParlak: 255,
    seciliTasarim: 0,
    gidiyor: false,
    bekleyen: null, // [durum, tasarimiKapat]
    sonDokunma: 0,
    zamanlayici: null,
  };

  const adlarTutuyor = () => e.sayi === LISTE.length;
  const efektAdi = (n) => (adlarTutuyor() && LISTE[n - 1] ? LISTE[n - 1][1] : `Efekt ${n}`);

  // ---------- çizim ----------

  function listeyiKur() {
    const kap = $("efekt-listesi");
    kap.innerHTML = "";
    const kartlar = adlarTutuyor()
      ? LISTE.map(([, ad, aciklama, grup], i) => ({ n: i + 1, ad, aciklama, grup }))
      : Array.from({ length: e.sayi }, (_, i) => ({ n: i + 1, ad: `Efekt ${i + 1}`, aciklama: "", grup: null }));
    const gruplar = adlarTutuyor() ? GRUPLAR : [[null, "Efektler"]];
    for (const [g, baslik] of gruplar) {
      const bolum = document.createElement("div");
      bolum.className = "efekt-grubu";
      const h = document.createElement("span");
      h.className = "grup-ad";
      h.textContent = baslik;
      const izgara = document.createElement("div");
      izgara.className = "efekt-izgara";
      for (const k of kartlar.filter((k) => k.grup === g)) {
        const b = document.createElement("button");
        b.className = "efekt-kart";
        b.dataset.n = k.n;
        b.innerHTML = "<strong></strong><span></span>";
        b.querySelector("strong").textContent = k.ad;
        b.querySelector("span").textContent = k.aciklama;
        b.onclick = () => efektSec(k.n);
        izgara.appendChild(b);
      }
      bolum.append(h, izgara);
      kap.appendChild(bolum);
    }
  }

  function ciz() {
    const kapali = !e.destekli || !e.durum;
    document.querySelectorAll("#gorunum-efekt input, #gorunum-efekt select, .efekt-kart").forEach((el) => (el.disabled = kapali));
    if (kapali) return;
    const s = e.durum;
    $("efekt-isik").checked = s.isik_acik;
    $("efekt-parlaklik").max = e.enParlak;
    for (const [id, deger] of [
      ["efekt-parlaklik", s.parlaklik],
      ["efekt-hiz", s.hiz],
      ["efekt-renk", s.renk],
      ["efekt-doygunluk", s.doygunluk],
    ]) {
      // Kullanıcı kaydırırken klavyeden gelen eski değer kaydırıcıyı geri çekmesin.
      if (document.activeElement !== $(id)) $(id).value = deger;
    }
    $("efekt-yan").value = s.yan_mod;
    const z = $("efekt-zaman");
    if (![...z.options].some((o) => Number(o.value) === s.isik_dk)) z.add(new Option(`${s.isik_dk} dakika tuşa basılmazsa`, s.isik_dk));
    z.value = s.isik_dk;
    renkIzleri();
    document.querySelectorAll(".efekt-kart").forEach((b) => b.classList.toggle("secili", Number(b.dataset.n) === s.efekt));

    let simdi;
    if (!s.isik_acik) simdi = "Işık kapalı";
    else if (e.seciliTasarim) simdi = `${e.seciliTasarim === 5 ? "MR" : "M" + e.seciliTasarim} tasarımı (bir efekt seçince kapanır)`;
    else simdi = efektAdi(s.efekt);
    $("efekt-simdi").textContent = simdi;
  }

  /** Renk ve doygunluk kaydırıcılarının izi seçili rengi göstersin. */
  function renkIzleri() {
    const h = (Number($("efekt-renk").value) / 255) * 360;
    $("efekt-doygunluk").style.setProperty("--iz", `linear-gradient(90deg, #fff, hsl(${h}, 100%, 50%))`);
    const sat = Number($("efekt-doygunluk").value) / 255;
    $("efekt-renk-ornek").style.background = `hsl(${h}, ${sat * 100}%, ${100 - sat * 50}%)`;
  }

  function notYaz(metin) {
    $("efekt-not").textContent = metin;
  }

  // ---------- klavye ----------

  async function yukle() {
    try {
      const s = await invoke("efekt_oku");
      const oncekiSayi = e.sayi;
      e.destekli = s.destekli;
      e.durum = s.durum;
      e.sayi = s.efekt_sayisi;
      e.enParlak = s.en_parlak || 255;
      e.seciliTasarim = s.secili_tasarim;
      if (!s.destekli) {
        notYaz("Klavyedeki firmware efektleri buradan ayarlamayı bilmiyor; firmware güncellemesi gerekiyor. FN + ← → ile seçilebilir.");
      } else if (!adlarTutuyor()) {
        notYaz(`Klavye ${e.sayi} efekt bildiriyor, bu program ${LISTE.length} efektin adını biliyor; adlar yerine numaralar gösteriliyor.`);
      } else {
        notYaz("Seçtiğin efekt hemen klavyede görünür. Ayarlar klavyede kalır (FN tuşlarıyla yaptığın gibi). Parlaklık tasarımları ve canlı modu da etkiler.");
      }
      if (e.sayi !== oncekiSayi) listeyiKur();
    } catch (err) {
      e.destekli = false;
      e.durum = null;
      notYaz(String(err));
    }
    ciz();
  }

  /** Aynı anda tek istek; kaydırırken biriken değişiklikler en son haliyle tek seferde gider. */
  async function gonder(tasarimiKapat = false) {
    if (!e.durum) return;
    e.sonDokunma = Date.now();
    if (e.gidiyor) {
      e.bekleyen = [{ ...e.durum }, tasarimiKapat || (e.bekleyen && e.bekleyen[1])];
      return;
    }
    e.gidiyor = true;
    try {
      await invoke("efekt_ayarla", { durum: { ...e.durum }, tasarimiKapat });
      if (tasarimiKapat) e.seciliTasarim = 0;
    } catch (err) {
      mesaj(String(err), "hata");
    } finally {
      e.gidiyor = false;
      ciz();
      if (e.bekleyen) {
        const [, kapat] = e.bekleyen;
        e.bekleyen = null;
        gonder(kapat);
      }
    }
  }

  function efektSec(n) {
    if (!e.durum) return;
    e.durum.efekt = n;
    e.durum.isik_acik = true;
    mesaj(`Efekt: ${efektAdi(n)}.`);
    ciz();
    gonder(true);
  }

  // ---------- başlangıç ----------

  function kur() {
    listeyiKur();
    const kaydirici = (id, alan) =>
      $(id).addEventListener("input", (ev) => {
        if (!e.durum) return;
        e.durum[alan] = Number(ev.target.value);
        renkIzleri();
        gonder();
      });
    kaydirici("efekt-parlaklik", "parlaklik");
    kaydirici("efekt-hiz", "hiz");
    kaydirici("efekt-renk", "renk");
    kaydirici("efekt-doygunluk", "doygunluk");
    $("efekt-isik").addEventListener("change", (ev) => {
      if (!e.durum) return;
      e.durum.isik_acik = ev.target.checked;
      gonder();
    });
    $("efekt-yan").addEventListener("change", (ev) => {
      if (!e.durum) return;
      e.durum.yan_mod = Number(ev.target.value);
      gonder();
    });
    YAN_MODLARI.forEach((ad, i) => $("efekt-yan").add(new Option(ad, i)));
    $("efekt-zaman").add(new Option("Hiç", 0));
    ZAMANLAR.forEach((dk) => $("efekt-zaman").add(new Option(`${dk} dakika tuşa basılmazsa${dk === 30 ? " (ekranla aynı)" : ""}`, dk)));
    $("efekt-zaman").addEventListener("change", (ev) => {
      if (!e.durum) return;
      e.durum.isik_dk = Number(ev.target.value);
      gonder();
    });
    ciz();
  }

  /** Bölüm açıkken klavyedeki değişiklikleri (FN tuşları, M tuşları) izler. */
  function goster() {
    yukle();
    clearInterval(e.zamanlayici);
    e.zamanlayici = setInterval(() => {
      if (!e.gidiyor && Date.now() - e.sonDokunma > 1500) yukle();
    }, 2000);
  }

  function gizle() {
    clearInterval(e.zamanlayici);
    e.zamanlayici = null;
  }

  return { kur, goster, gizle, LISTE };
})();
