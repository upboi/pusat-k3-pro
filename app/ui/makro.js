"use strict";

// Makrolar bölümü: kütüphane, tuşlara basarak kayıt, olay listesi düzenleme.
// Şimdilik sadece bilgisayarda: kütüphane %APPDATA%\local.pusat-k3.ayar\makrolar.json'da.
// Klavyeye makro yazma (0x0A + tuş ataması) ilk test kullanıcıyla yapılana kadar kilitli.

const Makro = (() => {
  const { invoke } = window.__TAURI__.core;
  const $ = (id) => document.getElementById(id);

  // KeyboardEvent.code -> [HID kodu, değiştirici mi, TR Q kapak yazısı]
  const KODLAR = (() => {
    const t = {};
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("").forEach((h, i) => (t["Key" + h] = [0x04 + i, false, h]));
    "1234567890".split("").forEach((r, i) => (t["Digit" + r] = [0x1e + i, false, r]));
    for (let i = 1; i <= 12; i++) t["F" + i] = [0x39 + i, false, "F" + i];
    for (let i = 1; i <= 9; i++) t["Numpad" + i] = [0x58 + i, false, "Num " + i];
    Object.assign(t, {
      Enter: [0x28, false, "Enter"],
      Escape: [0x29, false, "Esc"],
      Backspace: [0x2a, false, "⌫"],
      Tab: [0x2b, false, "Tab"],
      Space: [0x2c, false, "Boşluk"],
      Minus: [0x2d, false, "*"],
      Equal: [0x2e, false, "-"],
      BracketLeft: [0x2f, false, "Ğ"],
      BracketRight: [0x30, false, "Ü"],
      Backslash: [0x31, false, ","],
      Semicolon: [0x33, false, "Ş"],
      Quote: [0x34, false, "İ"],
      Backquote: [0x35, false, '"'],
      Comma: [0x36, false, "Ö"],
      Period: [0x37, false, "Ç"],
      Slash: [0x38, false, "."],
      CapsLock: [0x39, false, "Caps"],
      PrintScreen: [0x46, false, "PrtSc"],
      ScrollLock: [0x47, false, "ScrLk"],
      Pause: [0x48, false, "Pause"],
      Insert: [0x49, false, "Ins"],
      Home: [0x4a, false, "Home"],
      PageUp: [0x4b, false, "PgUp"],
      Delete: [0x4c, false, "Del"],
      End: [0x4d, false, "End"],
      PageDown: [0x4e, false, "PgDn"],
      ArrowRight: [0x4f, false, "→"],
      ArrowLeft: [0x50, false, "←"],
      ArrowDown: [0x51, false, "↓"],
      ArrowUp: [0x52, false, "↑"],
      NumLock: [0x53, false, "NumLk"],
      NumpadDivide: [0x54, false, "Num /"],
      NumpadMultiply: [0x55, false, "Num *"],
      NumpadSubtract: [0x56, false, "Num -"],
      NumpadAdd: [0x57, false, "Num +"],
      NumpadEnter: [0x58, false, "Num Enter"],
      Numpad0: [0x62, false, "Num 0"],
      NumpadDecimal: [0x63, false, "Num ,"],
      IntlBackslash: [0x64, false, "<"],
      ContextMenu: [0x65, false, "Menü"],
      ControlLeft: [0x01, true, "Sol Ctrl"],
      ShiftLeft: [0x02, true, "Sol Shift"],
      AltLeft: [0x04, true, "Sol Alt"],
      MetaLeft: [0x08, true, "Sol Win"],
      ControlRight: [0x10, true, "Sağ Ctrl"],
      ShiftRight: [0x20, true, "Sağ Shift"],
      AltRight: [0x40, true, "AltGr"],
      MetaRight: [0x80, true, "Sağ Win"],
    });
    return t;
  })();

  const m = {
    liste: [], // [{ ad, tekrar, olaylar: [{ kod, bas, ms }] }]
    secili: 0,
    kayit: null, // { sonZaman, sahteCtrl }
    kaydetZamanlayici: null,
    olcu: null,
  };

  const ad = (kod) => (KODLAR[kod] ? KODLAR[kod][2] : kod);
  const secili = () => m.liste[m.secili];

  function mesajYaz(metin, tur = "") {
    const el = $("mesaj");
    el.textContent = metin;
    el.className = "mesaj " + tur;
  }

  // ---------- kütüphane ----------

  async function yukle() {
    try {
      const veri = JSON.parse(await invoke("makrolar_oku"));
      m.liste = Array.isArray(veri) ? veri.filter((x) => x && Array.isArray(x.olaylar)) : [];
    } catch (e) {
      m.liste = [];
      mesajYaz("Makro kütüphanesi okunamadı: " + e, "hata");
    }
    if (!m.liste.length) m.liste.push(yeniMakro("Makro 1"));
    m.secili = 0;
    ciz();
  }

  function yeniMakro(adi) {
    return { ad: adi, tekrar: 1, olaylar: [] };
  }

  /** Değişiklikten sonra çağrılır: yarım saniye sonra diske yazar, ölçüyü yeniler. */
  function degisti() {
    clearTimeout(m.kaydetZamanlayici);
    m.kaydetZamanlayici = setTimeout(async () => {
      try {
        await invoke("makrolar_kaydet", { json: JSON.stringify(m.liste, null, 1) });
      } catch (e) {
        mesajYaz(String(e), "hata");
      }
    }, 500);
    olc();
  }

  async function olc() {
    const girdi = m.liste.map((x) => ({
      tekrar: Math.max(1, Math.min(255, x.tekrar | 0)),
      olaylar: x.olaylar
        .filter((o) => KODLAR[o.kod])
        .map((o) => ({ kod: KODLAR[o.kod][0], degistirici: KODLAR[o.kod][1], bas: o.bas, ms: o.ms })),
    }));
    try {
      m.olcu = await invoke("makro_olc", { makrolar: girdi });
    } catch (e) {
      m.olcu = null;
    }
    ozetCiz();
  }

  // ---------- kayıt ----------

  function kayitBaslat() {
    m.kayit = { sonZaman: null, sahteCtrl: false };
    window.addEventListener("keydown", tusOlayi, true);
    window.addEventListener("keyup", tusOlayi, true);
    $("makro-kayit").textContent = "■ Kaydı durdur";
    $("makro-kayit").classList.add("kayitta");
    $("makro-kayit-uyari").classList.remove("gizli");
    $("makro-kayit").blur();
  }

  function kayitDurdur() {
    window.removeEventListener("keydown", tusOlayi, true);
    window.removeEventListener("keyup", tusOlayi, true);
    const s = secili();
    // Son olaydan sonra beklemenin anlamı yok.
    if (s && s.olaylar.length) s.olaylar[s.olaylar.length - 1].ms = 0;
    m.kayit = null;
    $("makro-kayit").textContent = "● Kaydı başlat";
    $("makro-kayit").classList.remove("kayitta");
    $("makro-kayit-uyari").classList.add("gizli");
    ciz();
    degisti();
  }

  function tusOlayi(e) {
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    const s = secili();
    const bas = e.type === "keydown";
    if (!KODLAR[e.code]) {
      mesajYaz(`Bu tuş makroya eklenemiyor: ${e.code || e.key}`, "hata");
      return;
    }
    // Windows'ta AltGr, tarayıcıya önce sahte bir Sol Ctrl gönderir. Onu ayıkla.
    const son = s.olaylar[s.olaylar.length - 1];
    if (e.code === "AltRight" && bas && son && son.kod === "ControlLeft" && son.bas && e.timeStamp - m.kayit.sonZaman < 15) {
      s.olaylar.pop();
      m.kayit.sahteCtrl = true;
    }
    if (e.code === "ControlLeft" && !bas && m.kayit.sahteCtrl) {
      m.kayit.sahteCtrl = false;
      return;
    }
    // Bir önceki olayın beklemesi = bu olaya kadar geçen süre.
    const kip = $("makro-bekleme-kip").value;
    const sabit = Math.max(0, Number($("makro-sabit-ms").value) || 0);
    const yeniSon = s.olaylar[s.olaylar.length - 1];
    if (yeniSon && m.kayit.sonZaman !== null) {
      yeniSon.ms = kip === "gercek" ? Math.round(e.timeStamp - m.kayit.sonZaman) : kip === "sabit" ? sabit : 0;
    }
    s.olaylar.push({ kod: e.code, bas, ms: kip === "sabit" ? sabit : 0 });
    m.kayit.sonZaman = e.timeStamp;
    olaylariCiz();
    listeCiz();
    ozetCiz();
  }

  // ---------- çizim ----------

  function ciz() {
    listeCiz();
    const s = secili();
    $("makro-ad").value = s ? s.ad : "";
    $("makro-tekrar").value = s ? s.tekrar : 1;
    olaylariCiz();
    ozetCiz();
  }

  function listeCiz() {
    const ul = $("makro-liste");
    ul.innerHTML = "";
    m.liste.forEach((x, i) => {
      const li = document.createElement("li");
      li.className = i === m.secili ? "secili" : "";
      li.innerHTML = `<span class="ad"></span><span class="sayi"></span>`;
      li.querySelector(".ad").textContent = x.ad || "(adsız)";
      li.querySelector(".sayi").textContent = `${tusSayisi(x)} tuş`;
      li.onclick = () => {
        if (m.kayit) return;
        m.secili = i;
        ciz();
      };
      ul.appendChild(li);
    });
  }

  const tusSayisi = (x) => x.olaylar.filter((o) => o.bas).length;

  function olaylariCiz() {
    const ol = $("makro-olaylar");
    ol.innerHTML = "";
    const s = secili();
    if (!s || !s.olaylar.length) {
      const li = document.createElement("li");
      li.className = "bos";
      li.textContent = 'Boş. "Kaydı başlat"a bas, sonra tuşlara bas.';
      ol.appendChild(li);
      return;
    }
    s.olaylar.forEach((o, i) => {
      const li = document.createElement("li");
      li.className = o.bas ? "bas" : "birak";
      li.innerHTML =
        `<span class="no">${i + 1}</span>` +
        `<span class="yon" title="${o.bas ? "bas" : "bırak"}">${o.bas ? "↓" : "↑"}</span>` +
        `<span class="tus-adi"></span>` +
        `<label class="bekle">sonra <input type="number" min="0" max="40000" step="10"> ms</label>` +
        `<button class="ikincil kucuk sil" title="Bu olayı sil">✕</button>`;
      li.querySelector(".tus-adi").textContent = ad(o.kod);
      const giris = li.querySelector("input");
      giris.value = o.ms;
      giris.disabled = !!m.kayit;
      giris.onchange = () => {
        o.ms = Math.max(0, Math.min(40000, Math.round(Number(giris.value) || 0)));
        giris.value = o.ms;
        degisti();
        ozetCiz();
      };
      li.querySelector(".sil").onclick = () => {
        if (m.kayit) return;
        s.olaylar.splice(i, 1);
        olaylariCiz();
        listeCiz();
        degisti();
      };
      ol.appendChild(li);
    });
    ol.scrollTop = ol.scrollHeight;
  }

  function ozetCiz() {
    const s = secili();
    if (!s) return;
    const sure = s.olaylar.reduce((t, o) => t + o.ms, 0) * Math.max(1, s.tekrar);
    const acik = s.olaylar.filter((o) => o.bas).length - s.olaylar.filter((o) => !o.bas).length;
    let metin = `${tusSayisi(s)} tuş, ${s.olaylar.length} olay, ~${(sure / 1000).toFixed(2)} sn`;
    if (acik > 0) metin += ` · ⚠ ${acik} tuş bırakılmıyor`;
    $("makro-ozet").textContent = metin;
    const o = m.olcu;
    if (o) {
      $("makro-depo").textContent = o.hata
        ? `Klavye deposu: ${o.hata}`
        : `Bütün makrolar klavye deposunda ${o.depo_bayt} / ${o.depo_boyu} bayt tutar (en çok ${o.en_cok_makro} makro). Klavyenin bekleme birimi ~${o.birim_ms} ms.`;
      $("makro-depo").classList.toggle("hata", !!o.hata);
    }
  }

  // ---------- kurulum ----------

  function kur() {
    $("makro-kayit").onclick = () => (m.kayit ? kayitDurdur() : kayitBaslat());
    $("makro-yeni").onclick = () => {
      if (m.kayit) return;
      m.liste.push(yeniMakro(`Makro ${m.liste.length + 1}`));
      m.secili = m.liste.length - 1;
      ciz();
      degisti();
    };
    $("makro-kopyala").onclick = () => {
      if (m.kayit || !secili()) return;
      const k = JSON.parse(JSON.stringify(secili()));
      k.ad += " (kopya)";
      m.liste.splice(m.secili + 1, 0, k);
      m.secili++;
      ciz();
      degisti();
    };
    $("makro-sil").onclick = async () => {
      if (m.kayit || !secili()) return;
      const tamam = await sor(`"${secili().ad}" makrosu silinsin mi?`, "Sil");
      if (!tamam) return;
      m.liste.splice(m.secili, 1);
      if (!m.liste.length) m.liste.push(yeniMakro("Makro 1"));
      m.secili = Math.min(m.secili, m.liste.length - 1);
      ciz();
      degisti();
    };
    $("makro-temizle").onclick = () => {
      if (m.kayit || !secili()) return;
      secili().olaylar = [];
      ciz();
      degisti();
    };
    $("makro-hepsine-ms").onclick = () => {
      if (m.kayit || !secili()) return;
      const ms = Math.max(0, Number($("makro-sabit-ms").value) || 0);
      secili().olaylar.forEach((o, i, a) => (o.ms = i === a.length - 1 ? 0 : ms));
      olaylariCiz();
      degisti();
    };
    $("makro-ad").oninput = (e) => {
      secili().ad = e.target.value;
      listeCiz();
      degisti();
    };
    $("makro-tekrar").onchange = (e) => {
      const v = Math.max(1, Math.min(255, Math.round(Number(e.target.value) || 1)));
      e.target.value = v;
      secili().tekrar = v;
      degisti();
    };
    $("makro-bekleme-kip").onchange = () => {
      $("makro-sabit-ms").disabled = $("makro-bekleme-kip").value !== "sabit";
    };
    $("makro-sabit-ms").disabled = true;
    yukle().then(olc);
  }

  return { kur, kayitta: () => !!m.kayit, kayitDurdur };
})();
