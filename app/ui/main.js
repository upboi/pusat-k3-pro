"use strict";

const { invoke } = window.__TAURI__.core;

// Fiziksel düzen: tam boy ISO TR Q. [LED, x, y, genişlik, yükseklik, etiket]; birim = 1 tuş (u).
// LED numarası = satır × 20 + sütun (klavyenin tuş tablosundan, bkz. docs/PROTOKOL.md).
const TUSLAR = [
  // Satır 0
  [0, 0, 0, 1, 1, "Esc"],
  [1, 2, 0, 1, 1, "F1"], [2, 3, 0, 1, 1, "F2"], [3, 4, 0, 1, 1, "F3"], [4, 5, 0, 1, 1, "F4"],
  [5, 6.5, 0, 1, 1, "F5"], [6, 7.5, 0, 1, 1, "F6"], [7, 8.5, 0, 1, 1, "F7"], [8, 9.5, 0, 1, 1, "F8"],
  [9, 11, 0, 1, 1, "F9"], [10, 12, 0, 1, 1, "F10"], [11, 13, 0, 1, 1, "F11"], [12, 14, 0, 1, 1, "F12"],
  [14, 15.25, 0, 1, 1, "PrtSc"], [15, 16.25, 0, 1, 1, "ScrLk"], [16, 17.25, 0, 1, 1, "Pause"],
  [17, 18.5, 0, 1, 1, "☀/♪"], [18, 19.5, 0, 1, 1, "⏮"], [19, 20.5, 0, 1, 1, "⏯"], [13, 21.5, 0, 1, 1, "⏭"],
  // Satır 1
  [20, 0, 1.25, 1, 1, "\""],
  [21, 1, 1.25, 1, 1, "1"], [22, 2, 1.25, 1, 1, "2"], [23, 3, 1.25, 1, 1, "3"], [24, 4, 1.25, 1, 1, "4"],
  [25, 5, 1.25, 1, 1, "5"], [26, 6, 1.25, 1, 1, "6"], [27, 7, 1.25, 1, 1, "7"], [28, 8, 1.25, 1, 1, "8"],
  [29, 9, 1.25, 1, 1, "9"], [30, 10, 1.25, 1, 1, "0"], [31, 11, 1.25, 1, 1, "*"], [32, 12, 1.25, 1, 1, "-"],
  [33, 13, 1.25, 2, 1, "⌫"],
  [34, 15.25, 1.25, 1, 1, "Ins"], [35, 16.25, 1.25, 1, 1, "Home"], [36, 17.25, 1.25, 1, 1, "PgUp"],
  [37, 18.5, 1.25, 1, 1, "Num"], [38, 19.5, 1.25, 1, 1, "/"], [39, 20.5, 1.25, 1, 1, "*"], [107, 21.5, 1.25, 1, 1, "-"],
  // Satır 2
  [40, 0, 2.25, 1.5, 1, "Tab"],
  [41, 1.5, 2.25, 1, 1, "Q"], [42, 2.5, 2.25, 1, 1, "W"], [43, 3.5, 2.25, 1, 1, "E"], [44, 4.5, 2.25, 1, 1, "R"],
  [45, 5.5, 2.25, 1, 1, "T"], [46, 6.5, 2.25, 1, 1, "Y"], [47, 7.5, 2.25, 1, 1, "U"], [48, 8.5, 2.25, 1, 1, "I"],
  [49, 9.5, 2.25, 1, 1, "O"], [50, 10.5, 2.25, 1, 1, "P"], [51, 11.5, 2.25, 1, 1, "Ğ"], [52, 12.5, 2.25, 1, 1, "Ü"],
  [73, 13.75, 2.25, 1.25, 2, "↵"],
  [54, 15.25, 2.25, 1, 1, "Del"], [55, 16.25, 2.25, 1, 1, "End"], [56, 17.25, 2.25, 1, 1, "PgDn"],
  [57, 18.5, 2.25, 1, 1, "7"], [58, 19.5, 2.25, 1, 1, "8"], [59, 20.5, 2.25, 1, 1, "9"], [110, 21.5, 2.25, 1, 2, "+"],
  // Satır 3
  [60, 0, 3.25, 1.75, 1, "Caps"],
  [61, 1.75, 3.25, 1, 1, "A"], [62, 2.75, 3.25, 1, 1, "S"], [63, 3.75, 3.25, 1, 1, "D"], [64, 4.75, 3.25, 1, 1, "F"],
  [65, 5.75, 3.25, 1, 1, "G"], [66, 6.75, 3.25, 1, 1, "H"], [67, 7.75, 3.25, 1, 1, "J"], [68, 8.75, 3.25, 1, 1, "K"],
  [69, 9.75, 3.25, 1, 1, "L"], [70, 10.75, 3.25, 1, 1, "Ş"], [71, 11.75, 3.25, 1, 1, "İ"], [72, 12.75, 3.25, 1, 1, ","],
  [77, 18.5, 3.25, 1, 1, "4"], [78, 19.5, 3.25, 1, 1, "5"], [79, 20.5, 3.25, 1, 1, "6"],
  // Satır 4
  [80, 0, 4.25, 1.25, 1, "⇧"], [81, 1.25, 4.25, 1, 1, "<"],
  [82, 2.25, 4.25, 1, 1, "Z"], [83, 3.25, 4.25, 1, 1, "X"], [84, 4.25, 4.25, 1, 1, "C"], [85, 5.25, 4.25, 1, 1, "V"],
  [86, 6.25, 4.25, 1, 1, "B"], [87, 7.25, 4.25, 1, 1, "N"], [88, 8.25, 4.25, 1, 1, "M"], [89, 9.25, 4.25, 1, 1, "Ö"],
  [90, 10.25, 4.25, 1, 1, "Ç"], [91, 11.25, 4.25, 1, 1, "."], [93, 12.25, 4.25, 2.75, 1, "⇧"],
  [95, 16.25, 4.25, 1, 1, "↑"],
  [97, 18.5, 4.25, 1, 1, "1"], [98, 19.5, 4.25, 1, 1, "2"], [99, 20.5, 4.25, 1, 1, "3"], [109, 21.5, 4.25, 1, 2, "↵"],
  // Satır 5
  [100, 0, 5.25, 1.25, 1, "Ctrl"], [101, 1.25, 5.25, 1.25, 1, "Win"], [102, 2.5, 5.25, 1.25, 1, "Alt"],
  [103, 3.75, 5.25, 6.25, 1, ""], [104, 10, 5.25, 1.25, 1, "AltGr"], [105, 11.25, 5.25, 1.25, 1, "Fn"],
  [106, 12.5, 5.25, 1.25, 1, "☰"], [108, 13.75, 5.25, 1.25, 1, "Ctrl"],
  [114, 15.25, 5.25, 1, 1, "←"], [115, 16.25, 5.25, 1, 1, "↓"], [116, 17.25, 5.25, 1, 1, "→"],
  [118, 18.5, 5.25, 2, 1, "0"], [119, 20.5, 5.25, 1, 1, ","],
];
const GENISLIK = 22.5;
const YUKSEKLIK = 6.25;
const BOSLUK = 0.1; // tuşlar arası boşluk (u)

// QMK'da (Yol 2) ayrıca çizilen ışıklar. Konumlar tools/yol2/qmk_tanim_uret.py'deki fiziksel yerleşimden
// (Esc satırı y = 0 olacak şekilde kaydırıldı). Stok firmware bunları kendisi sürüyor, orada çizilmez.
// Üst şerit: tek renkli beyaz LED'ler (G1-G5, Rec, M1-M4, MR).
const UST_Y = -1.15;
const UST = [
  [120, 0, "G1"], [121, 1, "G2"], [122, 2, "G3"], [123, 3, "G4"], [124, 4, "G5"], [125, 5.25, "Rec"],
  [135, 11, "M1"], [136, 12, "M2"], [137, 13, "M3"], [138, 14, "M4"], [139, 15.25, "MR"],
].map(([led, x, etiket]) => [led, x, UST_Y, 1, 0.8, etiket]);
// Yan şeritler: 7'şer LED, arkadan öne. Işık tek saydam parçada karışıyor; noktalar keskin görünmez.
const YAN_Y = [1.45, 2.0, 2.6, 3.35, 3.85, 4.35, 4.85]; // LED merkezi
const YAN_SOL = [126, 127, 128, 129, 130, 131, 132];
const YAN_SAG = [133, 134, 74, 75, 76, 94, 96];
const YAN = YAN_Y.flatMap((y, i) => [
  [YAN_SOL[i], -0.95, y - 0.25, 0.5, 0.5, ""],
  [YAN_SAG[i], GENISLIK + 0.45, y - 0.25, 0.5, 0.5, ""],
]);
const EK = [...UST, ...YAN];
const TUM = [...TUSLAR, ...EK];
// Tek renkli beyaz LED'ler: rengin en parlak kanalı parlaklık olur (QMK, docs/CANLI_MOD.md).
const BEYAZ = new Set([120, 121, 122, 123, 124, 125, 135, 136, 137, 138, 139, 13, 17, 18, 19]);
const ETIKET = new Map(TUM.map(([led, , , , , e]) => [led, e]));

const HAZIR_RENKLER = ["ff0000", "ff6a00", "ffd400", "00ff00", "00ffff", "0060ff", "0000ff", "8000ff", "ff00aa", "ffffff"];

const d = {
  okunan: null, // [4] Uint8Array(432): klavyedeki son okunan hal
  duzen: null, // [4] Uint8Array(432): düzenlenen hal
  adlar: [],
  m: 1,
  arac: "firca",
  renk: [255, 0, 0],
  boyaniyor: false,
  fircaDegdi: false,
  son: JSON.parse(localStorage.getItem("sonRenkler") || "[]"),
  pencereAcik: true, // tepsideyken false: canlı önizleme kendiliğinden açılmaz
  gecmis: [], // M başına geri adım yığını (Uint8Array kopyaları)
  gorunum: "isik", // "isik" | "makro"
  // Takılı firmware: "stok" (Yol 1, M1-M4 klavyede) | "qmk" (Yol 2, tasarımlar bu bilgisayarda) | null.
  firmware: null,
  // Düzenlenen verinin kaynağı: "klavye" (stok, okunan = klavyedeki) | "pc" (okunan = son kaydedilen).
  kaynak: null,
  canli: false, // QMK canlı mod açık
  // QMK: klavyede kayıtlı tasarımlar (Uint8Array(420) ya da null = kayıtlı değil). null: okunmadı.
  klavyede: null,
  klavyeDestekli: false, // firmware tasarım saklamayı biliyor mu (protokol 2)
};

const GECMIS_SINIRI = 100;
let okunuyor = false; // stok klavyeden okuma sürüyor

const $ = (id) => document.getElementById(id);
const tusEl = new Map(); // LED -> div

/** Tasarımlar bilgisayarda (QMK); "Klavyeye yaz" yok, değişiklikler kendiliğinden kaydedilir. */
const pc = () => d.kaynak === "pc";
/** Setlerin numaraları: stokta M1-M4, QMK'da ayrıca MR (5). */
const setler = () => (d.duzen ? d.duzen.map((_, i) => i + 1) : []);
const setAdi = (m) => (pc() && m === 5 ? "MR" : "M" + m);
const KARE = 420; // QMK canlı tampon / klavyedeki tasarım (140 LED × RGB)

/** Çizilen ve desenlerin uygulandığı ışıklar. */
const cizilenler = () => (pc() ? TUM : TUSLAR);

// ---------- yardımcılar ----------

const hex = (rgb) => rgb.map((v) => v.toString(16).padStart(2, "0")).join("");
function hexCoz(s) {
  const t = s.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(t)) return null;
  return [0, 2, 4].map((i) => parseInt(t.slice(i, i + 2), 16));
}
const renkAl = (set, led) => [set[led * 3], set[led * 3 + 1], set[led * 3 + 2]];
function renkKoy(set, led, rgb) {
  set[led * 3] = rgb[0];
  set[led * 3 + 1] = rgb[1];
  set[led * 3 + 2] = rgb[2];
}
const ayni = (a, b) => a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
const sonukMu = (rgb) => rgb[0] === 0 && rgb[1] === 0 && rgb[2] === 0;

function degisenSayisi(m) {
  if (!d.okunan) return 0;
  const a = d.okunan[m - 1], b = d.duzen[m - 1];
  let n = 0;
  for (let led = 0; led < 144; led++) if (!ayni(renkAl(a, led), renkAl(b, led))) n++;
  return n;
}

function mesaj(metin, tur = "") {
  const el = $("mesaj");
  el.textContent = metin;
  el.className = "mesaj " + tur;
}

function mesgul(acik) {
  document.body.classList.toggle("mesgul", acik);
}

function sor(metin, evet = "Evet") {
  return new Promise((coz) => {
    $("pencere-metin").textContent = metin;
    $("pencere-evet").textContent = evet;
    $("pencere").classList.remove("gizli");
    const bitir = (sonuc) => {
      $("pencere").classList.add("gizli");
      $("pencere-evet").onclick = $("pencere-hayir").onclick = null;
      coz(sonuc);
    };
    $("pencere-evet").onclick = () => bitir(true);
    $("pencere-hayir").onclick = () => bitir(false);
  });
}

// ---------- klavye çizimi ----------

function boyutla() {
  const kutu = document.querySelector(".klavye-kutu");
  const [x0, x1, y0] = pc() ? [-1.05, GENISLIK + 1.05, UST_Y] : [0, GENISLIK, 0];
  const u = Math.max(30, Math.floor((kutu.clientWidth - 44) / (x1 - x0)));
  document.documentElement.style.setProperty("--u", u + "px");
  const k = $("klavye");
  k.style.width = (x1 - x0) * u + "px";
  k.style.height = (YUKSEKLIK - y0) * u + "px";
  for (const [led, x, y, w, h] of TUM) {
    const el = tusEl.get(led);
    el.style.left = (x - x0 + BOSLUK / 2) * u + "px";
    el.style.top = (y - y0 + BOSLUK / 2) * u + "px";
    el.style.width = (w - BOSLUK) * u + "px";
    el.style.height = (h - BOSLUK) * u + "px";
  }
}

function olustur() {
  const k = $("klavye");
  const ekler = new Set(EK.map(([led]) => led));
  const yanlar = new Set([...YAN_SOL, ...YAN_SAG]);
  for (const [led, , , , , etiket] of TUM) {
    const el = document.createElement("div");
    el.className = "tus" + (ekler.has(led) ? " ek" : "") + (yanlar.has(led) ? " yan" : "");
    el.textContent = etiket;
    el.dataset.led = led;
    el.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      d.boyaniyor = d.arac !== "damlalik";
      if (d.boyaniyor) kaydet();
      uygula(led);
    });
    el.addEventListener("mouseenter", () => {
      if (d.boyaniyor) uygula(led);
    });
    k.appendChild(el);
    tusEl.set(led, el);
  }
  window.addEventListener("mouseup", () => {
    if (d.boyaniyor && d.fircaDegdi && d.arac === "firca") sonaEkle(d.renk);
    d.boyaniyor = false;
    d.fircaDegdi = false;
  });
  boyutla();
  window.addEventListener("resize", boyutla);
}

function ciz() {
  const yuklu = !!d.duzen;
  document.querySelector(".klavye-kutu").classList.toggle("bos", !yuklu);
  $("yaz").disabled = $("geri-al").disabled = !yuklu || degisenSayisi(d.m) === 0;
  $("geri-adim").disabled = !yuklu || d.gecmis[d.m - 1].length === 0;
  kaydetDugmesi();
  sekmeleriCiz();
  if (!yuklu) return;
  const set = d.duzen[d.m - 1], eski = d.okunan[d.m - 1];
  for (const [led] of cizilenler()) {
    const el = tusEl.get(led);
    const c = renkAl(set, led);
    const sonuk = sonukMu(c);
    // QMK'da beyaz LED'ler rengin en parlak kanalı kadar beyaz yanar; ekranda da öyle görünsün.
    const beyaz = pc() && BEYAZ.has(led);
    const g = beyaz ? Array(3).fill(Math.max(...c)) : c;
    el.classList.toggle("sonuk", sonuk);
    el.classList.toggle("degisti", !pc() && !ayni(c, renkAl(eski, led)));
    if (sonuk) {
      el.style.background = "";
      el.style.color = "";
      el.style.boxShadow = "";
    } else {
      const parlak = (0.299 * g[0] + 0.587 * g[1] + 0.114 * g[2]) / 255 > 0.55;
      el.style.background = `rgb(${g[0]}, ${g[1]}, ${g[2]})`;
      el.style.color = parlak ? "#111" : "#fff";
      el.style.boxShadow = `0 0 calc(var(--u) * 0.35) rgba(${g[0]}, ${g[1]}, ${g[2]}, 0.45)`;
    }
    const ad = d.adlar[led] ? ` · tabloda: ${d.adlar[led]}` : ETIKET.get(led) ? ` · ${ETIKET.get(led)}` : "";
    const tur = beyaz ? " · tek renkli beyaz LED (en parlak kanal = parlaklık)" : "";
    el.title = `LED ${led}${ad} · #${hex(c)}${sonuk ? " (sönük)" : ""}${tur}`;
  }
  if (pc()) {
    kayitPlanla();
    canliGonder();
  }
}

function sekmeleriCiz() {
  const nav = $("sekmeler");
  nav.innerHTML = "";
  $("kaynak-not").textContent = pc() ? Ayar.aciklama(d.m) : ""; // seçili M'nin canlı kaynağı (Ayarlar)
  for (const m of setler().length ? setler() : [1, 2, 3, 4]) {
    const b = document.createElement("button");
    b.className = m === d.m ? "secili" : "";
    b.textContent = setAdi(m);
    if (pc()) klavyeIsareti(b, m);
    else if (degisenSayisi(m) > 0) {
      const s = document.createElement("span");
      s.className = "kirli";
      s.textContent = "●";
      s.title = "Yazılmamış değişiklik var";
      b.appendChild(s);
    }
    b.onclick = () => {
      d.m = m;
      ciz();
    };
    nav.appendChild(b);
  }
}

// ---------- araçlar ----------

function uygula(led) {
  if (!d.duzen) return;
  const set = d.duzen[d.m - 1];
  if (d.arac === "damlalik") {
    const c = renkAl(set, led);
    if (!sonukMu(c)) renkSec(c);
    aracSec("firca");
    return;
  }
  renkKoy(set, led, d.arac === "silgi" ? [0, 0, 0] : d.renk);
  d.fircaDegdi = true;
  ciz();
}

function aracSec(arac) {
  d.arac = arac;
  document.querySelectorAll(".arac").forEach((b) => b.classList.toggle("secili", b.dataset.arac === arac));
}

function renkSec(rgb) {
  d.renk = rgb.slice();
  $("renk").value = "#" + hex(rgb);
  $("renk-hex").value = hex(rgb);
}

function renkKutusu(h, kap) {
  const b = document.createElement("button");
  b.className = "renk-kutu";
  b.style.background = "#" + h;
  b.title = "#" + h;
  b.onclick = () => {
    renkSec(hexCoz(h));
    aracSec("firca");
  };
  kap.appendChild(b);
}

function sonaEkle(rgb) {
  const h = hex(rgb);
  d.son = [h, ...d.son.filter((x) => x !== h)].slice(0, 10);
  localStorage.setItem("sonRenkler", JSON.stringify(d.son));
  sonRenkleriCiz();
}

function sonRenkleriCiz() {
  const kap = $("son-renkler");
  kap.innerHTML = "";
  d.son.forEach((h) => renkKutusu(h, kap));
}

function hepsine(rgb) {
  if (!d.duzen) return;
  kaydet();
  const set = d.duzen[d.m - 1];
  for (const [led] of cizilenler()) renkKoy(set, led, rgb);
  ciz();
}

// ---------- geri adım ----------

/** Düzenlemeden önce çağrılır: seçili M'nin şimdiki halini geri adım yığınına koyar. */
function kaydet() {
  if (!d.duzen) return;
  const y = d.gecmis[d.m - 1];
  y.push(Uint8Array.from(d.duzen[d.m - 1]));
  if (y.length > GECMIS_SINIRI) y.shift();
}

function geriAdim() {
  const y = d.gecmis[d.m - 1];
  if (!d.duzen || !y.length) return;
  d.duzen[d.m - 1] = y.pop();
  mesaj(`${setAdi(d.m)}: son değişiklik geri alındı${pc() ? "." : " (klavyeye bir şey gönderilmedi)."}`);
  ciz();
}

// ---------- desenler (desen.js) ----------

/** Desenin uygulanacağı tuşlar: hepsi ya da sadece yanan (sönük olmayan) tuşlar. Konum = tuş merkezi. */
function hedefTuslar() {
  const set = d.duzen[d.m - 1];
  const sadeceYanan = $("sadece-yanan").checked;
  return cizilenler().filter(([led]) => !sadeceYanan || !sonukMu(renkAl(set, led))).map(([led, x, y, w, h]) => ({
    led,
    x: x + w / 2,
    y: y + h / 2,
  }));
}

function desenUygula(ad, hesapla) {
  if (!d.duzen) return;
  const tuslar = hedefTuslar();
  if (!tuslar.length) {
    mesaj("Yanan tuş yok. \"Sadece yanan tuşlara\" kapalıyken bütün klavyeye uygulanır.", "hata");
    return;
  }
  kaydet();
  const set = d.duzen[d.m - 1];
  for (const [led, rgb] of hesapla(tuslar)) renkKoy(set, led, rgb);
  mesaj(`${setAdi(d.m)}: ${ad} uygulandı (${tuslar.length} ışık).${sonNot()}`);
  ciz();
}

/** Değişiklik mesajlarının sonuna: değişikliğin nereye gittiği. */
function sonNot() {
  if (!pc()) return ' Sadece ekranda; yazmak için "Klavyeye yaz".';
  return d.canli ? " Klavyede canlı (sadece RAM)." : "";
}

function grubuBoya(ad, ledler) {
  if (!d.duzen) return;
  kaydet();
  const set = d.duzen[d.m - 1];
  for (const led of ledler) renkKoy(set, led, d.renk);
  sonaEkle(d.renk);
  mesaj(`${setAdi(d.m)}: ${ad} #${hex(d.renk)} ile boyandı.`);
  ciz();
}

function desenleriKur() {
  const yon = $("desen-yon");
  for (const [deger, ad] of Desen.YONLER) yon.add(new Option(ad, deger));
  const seciliYon = () => yon.value;

  $("grad-cevir").onclick = () => {
    const a = $("grad-1").value;
    $("grad-1").value = $("grad-2").value;
    $("grad-2").value = a;
  };
  $("grad-uygula").onclick = () => {
    const duraklar = [hexCoz($("grad-1").value), hexCoz($("grad-2").value)];
    desenUygula("gradyan", (t) => Desen.gradyan(t, seciliYon(), duraklar));
  };
  $("gok-uygula").onclick = () => {
    const tur = Number($("gok-tur").value);
    desenUygula("gökkuşağı", (t) => Desen.gokkusagi(t, seciliYon(), tur));
  };

  for (const tema of Desen.TEMALAR) {
    const b = document.createElement("button");
    b.className = "ikincil tema";
    b.textContent = tema.ad;
    const renkler = tema.duraklar.map((c) => `rgb(${c.join(",")})`).join(", ");
    b.style.setProperty("--onizleme", `linear-gradient(90deg, ${renkler})`);
    b.title = `${tema.ad} teması (seçili yönde)`;
    b.onclick = () => desenUygula(`"${tema.ad}" teması`, (t) => Desen.gradyan(t, seciliYon(), tema.duraklar));
    $("temalar").appendChild(b);
  }

  const qmkGruplari = [
    ["Yan şeritler", [...YAN_SOL, ...YAN_SAG]],
    ["Üst şerit", UST.map(([led]) => led)],
  ];
  for (const [ad, ledler] of [...Desen.GRUPLAR, ...qmkGruplari]) {
    const b = document.createElement("button");
    b.className = "ikincil" + (qmkGruplari.some(([a]) => a === ad) ? " sadece-qmk" : "");
    b.textContent = ad;
    b.title = `${ad} tuşlarını fırça rengine boya`;
    b.onclick = () => grubuBoya(ad, ledler);
    $("gruplar").appendChild(b);
  }
}

// ---------- klavye işlemleri ----------

async function durumKontrol() {
  const r = $("baglanti");
  try {
    const s = await invoke("durum");
    if (s.orijinal_acik) {
      r.textContent = "Orijinal program açık: kapat";
      r.className = "rozet uyari";
    } else if (s.firmware === "qmk") {
      r.textContent = s.kaynak ? `QMK bağlı · ${s.kaynak} canlı` : s.canli ? "QMK bağlı · canlı" : "QMK bağlı";
      r.className = "rozet iyi";
    } else if (s.firmware === "stok") {
      r.textContent = "Stok firmware bağlı";
      r.className = "rozet iyi";
    } else {
      r.textContent = "Klavye bulunamadı";
      r.className = "rozet hata";
    }
    // Canlı mod kendiliğinden durduysa (klavye çıkarıldı vb.) düğmeyi kapat. İstek kalır: klavye geri
    // takılınca yeniden açılır.
    if (d.canli && !s.canli) {
      d.canli = false;
      $("canli").checked = false;
      mesaj(s.canli_hata || "Canlı mod durdu.", "hata");
    }
    await firmwareDegisti(s.firmware, s.orijinal_acik);
    return s;
  } catch (e) {
    r.textContent = "Durum alınamadı";
    r.className = "rozet hata";
    return null;
  }
}

/** Takılı firmware'e göre arayüzü ayarlar; gerekirse verileri yükler. */
async function firmwareDegisti(fw, orijinalAcik) {
  const onceki = d.firmware;
  // Stok klavyeyi okumak için: orijinal program kapalı olmalı, başka bir okuma sürmemeli.
  const stokOkunabilir = fw === "stok" && !orijinalAcik && !okunuyor;
  d.firmware = fw;
  if (fw) localStorage.setItem("sonFirmware", fw);
  // Klavye takılı değilse son bilinen firmware'in düzeni kalır (QMK tasarımları klavyesiz de düzenlenir).
  const kaynak = (fw || localStorage.getItem("sonFirmware")) === "qmk" ? "pc" : "klavye";
  if (kaynak !== d.kaynak) {
    d.kaynak = kaynak;
    if (kaynak !== "pc" && d.gorunum === "efekt") gorunumSec("isik"); // Efektler sadece QMK'da
    document.body.classList.toggle("qmk", kaynak === "pc");
    $("alt-not").textContent =
      kaynak === "pc"
        ? "Tasarımlar bu bilgisayarda saklanır, değişiklikler kendiliğinden kaydedilir. Canlı mod sadece klavyenin RAM'ine yazar; flash'a hiçbir şey gitmez."
        : "Her yazma klavyenin kalıcı hafızasına gider; sadece değişen tuşlar gönderilir ve önce yedek alınır.";
    $("bos-mesaj").textContent =
      kaynak === "pc" ? "Tasarımlar yüklenemedi." : 'Klavye okunmadı. "Klavyeden oku"ya bas.';
    boyutla();
    if (kaynak === "pc") await tasarimlariYukle();
    else {
      d.okunan = d.duzen = null;
      ciz();
      if (stokOkunabilir) oku(true);
    }
  } else if (stokOkunabilir && onceki !== "stok" && !d.duzen) {
    oku(true); // stok klavye sonradan takıldı
  }
  if (fw === "qmk" && onceki !== "qmk" && d.duzen) {
    // Önce klavyedeki tasarımlar (kısa bağlantı), sonra istenmişse canlı mod.
    await klavyeTasarimlariOku();
    if (localStorage.getItem("canli") === "1" && !d.canli && d.gorunum !== "efekt" && d.pencereAcik) canliAyarla(true);
  } else if (fw !== "qmk" && onceki === "qmk") {
    d.klavyeDestekli = false;
    d.klavyede = null;
    ciz();
  }
}

// ---------- QMK: bilgisayarda saklanan tasarımlar ----------

let kayitZamani = null;

async function tasarimlariYukle() {
  try {
    const setler = await invoke("tasarimlari_oku");
    d.okunan = setler.map((v) => Uint8Array.from(v));
    d.duzen = setler.map((v) => Uint8Array.from(v));
    d.adlar = [];
    d.gecmis = d.duzen.map(() => []);
    if (d.m > d.duzen.length) d.m = 1;
  } catch (e) {
    d.okunan = d.duzen = null;
    mesaj(String(e), "hata");
  }
  ciz();
}

/** Kaydedilmemiş değişiklik varsa kısa bir beklemeden sonra kaydeder (fırça darbesi bitsin diye). */
function kayitPlanla() {
  if (!pc() || !d.duzen || !setler().some((m) => degisenSayisi(m) > 0)) return;
  clearTimeout(kayitZamani);
  kayitZamani = setTimeout(tasarimlariKaydet, 400);
}

async function tasarimlariKaydet() {
  if (!pc() || !d.duzen) return;
  const anlik = d.duzen.map((v) => Uint8Array.from(v));
  try {
    await invoke("tasarimlari_kaydet", { setler: anlik.map((v) => Array.from(v)) });
    d.okunan = anlik;
  } catch (e) {
    mesaj(`Kaydedilemedi: ${e}`, "hata");
  }
}

// ---------- QMK: klavyede saklanan tasarımlar ----------

/** Seçili tasarımın ilk 420 baytı klavyedekiyle aynı mı? (klavyede yoksa false) */
function klavyedekiyleAyni(m) {
  const k = d.klavyede && d.klavyede[m - 1];
  if (!k || !d.duzen) return false;
  const t = d.duzen[m - 1];
  for (let i = 0; i < KARE; i++) if (t[i] !== k[i]) return false;
  return true;
}

function klavyeIsareti(b, m) {
  if (!d.klavyeDestekli || !d.klavyede) return;
  const s = document.createElement("span");
  if (!d.klavyede[m - 1]) {
    b.title = `${setAdi(m)} klavyede kayıtlı değil`;
    return;
  }
  if (klavyedekiyleAyni(m)) {
    s.className = "kayitli";
    s.textContent = "✓";
    b.title = `${setAdi(m)} klavyede kayıtlı (klavyede ${setAdi(m)} tuşuyla açılır)`;
  } else {
    s.className = "kirli";
    s.textContent = "●";
    b.title = `${setAdi(m)} klavyedeki kayıttan farklı; saklamak için "Klavyeye kaydet"`;
  }
  b.appendChild(s);
}

/** Klavyedekinden farklı olan tasarımlar. Tamamen sönük olanlar atlanır (boş M'ye basmak bir şey yapmasın). */
function kaydedilecekler() {
  if (!d.duzen || !d.klavyeDestekli) return [];
  return setler().filter((m) => !klavyedekiyleAyni(m) && d.duzen[m - 1].slice(0, KARE).some((x) => x > 0));
}

function kaydetDugmesi() {
  const b = $("klavyeye-kaydet");
  if (!pc()) return;
  const h = $("hepsini-kaydet");
  const bekleyen = kaydedilecekler();
  h.disabled = bekleyen.length === 0;
  h.title = bekleyen.length
    ? `Klavyedekinden farklı olanları kaydeder: ${bekleyen.map(setAdi).join(", ")}. Firmware güncellemesinden sonra hepsini geri yüklemek için.`
    : "Hepsi klavyedekiyle aynı (tamamen sönük tasarımlar sayılmaz).";
  if (!d.klavyeDestekli) {
    b.disabled = true;
    b.title = d.firmware === "qmk"
      ? "Klavyedeki firmware tasarım saklamayı bilmiyor (güncelleme gerekiyor)."
      : "Klavye bağlı değil.";
    return;
  }
  const ayni = klavyedekiyleAyni(d.m);
  b.disabled = !d.duzen || ayni;
  b.title = ayni
    ? `${setAdi(d.m)} klavyedekiyle aynı.`
    : `${setAdi(d.m)} tasarımını klavyenin kalıcı hafızasına yazar. Klavyede ${setAdi(d.m)} tuşuyla açılır, tekrar basınca efekte döner.`;
}

/** Klavyedeki tasarımları okur (sadece okuma). Eski firmware'de saklama yok: düğme kapalı kalır. */
async function klavyeTasarimlariOku() {
  try {
    const s = await invoke("klavye_tasarimlari");
    d.klavyeDestekli = s.destekli;
    d.klavyede = s.destekli ? s.tasarimlar.map((t) => (t ? Uint8Array.from(t) : null)) : null;
  } catch (e) {
    d.klavyeDestekli = false;
    d.klavyede = null;
    mesaj(`Klavyedeki tasarımlar okunamadı: ${e}`, "hata");
  }
  ciz();
}

/** Bir tasarımı klavyeye yazar. Doğrulanırsa yazılan sayfa sayısı, doğrulanmazsa hata. */
async function tasarimKaydet(m) {
  const kare = Array.from(d.duzen[m - 1]);
  const s = await invoke("klavyeye_kaydet", { n: m, kare });
  if (!s.dogrulandi) throw new Error(`${setAdi(m)} kaydedildi ama geri okunan farklı çıktı`);
  d.klavyede[m - 1] = Uint8Array.from(kare.slice(0, KARE));
  return s.sayfa;
}

async function klavyeyeKaydet() {
  const m = d.m;
  if (!pc() || !d.duzen || !d.klavyeDestekli) return;
  $("klavyeye-kaydet").disabled = true;
  mesgul(true);
  mesaj(`${setAdi(m)} klavyeye kaydediliyor…`);
  try {
    const sayfa = await tasarimKaydet(m);
    const ne = sayfa ? `${sayfa} flash sayfası yazıldı` : "klavyedeki zaten aynıydı, flash'a yazılmadı";
    mesaj(`${setAdi(m)} klavyeye kaydedildi (${ne}, geri okuma doğrulandı). Klavyede ${setAdi(m)} tuşuyla açılır.`, "iyi");
  } catch (e) {
    mesaj(`${e}. Klavyedeki tasarımlar yeniden okunuyor.`, "hata");
    await klavyeTasarimlariOku();
  } finally {
    mesgul(false);
    ciz();
  }
}

/** Klavyedekinden farklı bütün tasarımları sırayla yazar (ör. firmware güncellemesinden sonra). Hata alan
 * bir kez daha denenir; yine olmazsa atlanır, diğerleri sürer. */
async function hepsiniKaydet() {
  const liste = kaydedilecekler();
  if (!pc() || !liste.length) return;
  $("hepsini-kaydet").disabled = true;
  mesgul(true);
  let sayfa = 0;
  const biten = [];
  const hatalar = [];
  for (const [i, m] of liste.entries()) {
    mesaj(`${setAdi(m)} klavyeye kaydediliyor… (${i + 1}/${liste.length})`);
    for (let deneme = 1; ; deneme++) {
      try {
        sayfa += await tasarimKaydet(m);
        biten.push(setAdi(m));
        break;
      } catch (e) {
        if (deneme < 2) {
          await new Promise((r) => setTimeout(r, 700));
          continue;
        }
        hatalar.push(`${setAdi(m)}: ${e}`);
        break;
      }
    }
  }
  if (hatalar.length) {
    const once = biten.length ? `${biten.join(", ")} kaydedildi. ` : "";
    mesaj(`${once}Kaydedilemedi: ${hatalar.join(" · ")}`, "hata");
    await klavyeTasarimlariOku();
  } else {
    mesaj(`${biten.join(", ")} klavyeye kaydedildi (${sayfa} flash sayfası, hepsi geri okunup doğrulandı).`, "iyi");
  }
  mesgul(false);
  ciz();
}

// ---------- QMK: canlı mod ----------

let canliGidiyor = false;
let canliBekleyen = false;

async function canliAyarla(acik) {
  localStorage.setItem("canli", acik ? "1" : "0");
  if (acik && !d.canli) {
    if (d.firmware !== "qmk" || !d.duzen) {
      $("canli").checked = false;
      mesaj("Canlı mod için klavyede QMK takılı olmalı. Klavye takılınca kendiliğinden açılır.", "hata");
      return;
    }
    $("canli").disabled = true;
    try {
      await invoke("canli_baslat", { kare: Array.from(d.duzen[d.m - 1]) });
      d.canli = true;
      mesaj(`${setAdi(d.m)} klavyede canlı. Sadece RAM'e yazılıyor; kapatınca ya da program kapanınca klavye kendi efektine döner.`, "iyi");
      canliGonder(); // açılırken yapılan değişiklikler
    } catch (e) {
      mesaj(String(e), "hata");
    } finally {
      $("canli").disabled = false;
    }
  } else if (!acik && d.canli) {
    d.canli = false;
    try {
      await invoke("canli_durdur");
      mesaj("Canlı mod kapandı; klavye kendi efektine döndü.");
    } catch (e) {
      mesaj(String(e), "hata");
    }
  }
  $("canli").checked = d.canli;
  durumKontrol();
}

/** Canlı modu kapatır ama isteği (anahtarın hatırlanan hali) değiştirmez. */
async function canliDuraklat() {
  d.canli = false;
  $("canli").checked = false;
  try {
    await invoke("canli_durdur");
  } catch (e) {
    mesaj(String(e), "hata");
  }
}

/** Seçili tasarımı klavyeye gönderir. Aynı anda tek istek; arada biriken değişiklikler tek seferde gider. */
async function canliGonder() {
  if (!d.canli || !d.duzen) return;
  if (canliGidiyor) {
    canliBekleyen = true;
    return;
  }
  canliGidiyor = true;
  try {
    await invoke("canli_kare", { kare: Array.from(d.duzen[d.m - 1]) });
  } catch (e) {
    d.canli = false;
    $("canli").checked = false;
    mesaj(String(e), "hata");
  } finally {
    canliGidiyor = false;
    if (canliBekleyen) {
      canliBekleyen = false;
      canliGonder();
    }
  }
}

async function oku(sormadan = false) {
  const kirli = setler().filter((m) => degisenSayisi(m) > 0);
  if (!sormadan && kirli.length) {
    const tamam = await sor(
      `${kirli.map((m) => "M" + m).join(", ")} içinde yazılmamış değişiklikler var.\nKlavyeden okursan bunlar kaybolur. Devam edilsin mi?`,
      "Oku, değişiklikleri at",
    );
    if (!tamam) return;
  }
  mesgul(true);
  okunuyor = true;
  mesaj("Klavyeden okunuyor…");
  try {
    const s = await invoke("oku");
    d.okunan = s.setler.map((v) => Uint8Array.from(v));
    d.duzen = s.setler.map((v) => Uint8Array.from(v));
    d.adlar = s.adlar;
    d.gecmis = d.duzen.map(() => []);
    if (d.m > d.duzen.length) d.m = 1;
    mesaj("M1-M4 klavyeden okundu.", "iyi");
  } catch (e) {
    mesaj(String(e), "hata");
  } finally {
    okunuyor = false;
    mesgul(false);
    ciz();
  }
}

async function yaz() {
  const m = d.m;
  const n = degisenSayisi(m);
  if (!n) return;
  const eski = Array.from(d.okunan[m - 1]);
  const yeni = Array.from(d.duzen[m - 1]);
  let on;
  try {
    on = await invoke("yazma_onizleme", { m, eski, yeni });
  } catch (e) {
    mesaj(String(e), "hata");
    return;
  }
  const tamam = await sor(
    `M${m} içinde ${n} tuşun rengi değişecek.\n\n` +
      `Önce M${m}'nin klavyedeki şimdiki hali yedeklenir, sonra sadece değişen tuşlar yazılır. Yazılan renk klavyenin kalıcı hafızasına (flash) gider.\n\n` +
      `Flash: ${on.sayfa_dongusu} sayfa yazması. Bu programla M${m}'nin en çok yazılan sayfası şu an ${on.en_cok_yazilan} kez yazılmış ` +
      `(sayfa başına ömür en az ${on.sayfa_omru.toLocaleString("tr-TR")}). Tasarımı ekranda bitirip tek seferde yazmak flash'ı korur.`,
    "Klavyeye yaz",
  );
  if (!tamam) return;
  mesgul(true);
  mesaj(`M${m} yazılıyor…`);
  try {
    const s = await invoke("yaz", { m, eski, yeni });
    if (s.dogrulandi) {
      d.okunan[m - 1] = Uint8Array.from(d.duzen[m - 1]);
      mesaj(
        `M${m} yazıldı: ${s.degisen_led} tuş, ${s.paket} paket, ${s.sayfa_dongusu} sayfa yazması ` +
          `(en çok yazılan sayfa: ${s.en_cok_yazilan}). Geri okuma doğrulandı. Yedek: ${s.yedek}`,
        "iyi",
      );
    } else {
      mesaj(`M${m} yazıldı ama geri okunan farklı çıktı! Klavyeden yeniden okunuyor. Yedek: ${s.yedek}`, "hata");
      await oku(true);
    }
  } catch (e) {
    mesaj(String(e), "hata");
  } finally {
    mesgul(false);
    ciz();
  }
}

function geriAl() {
  if (!d.okunan) return;
  kaydet();
  d.duzen[d.m - 1] = Uint8Array.from(d.okunan[d.m - 1]);
  mesaj(`M${d.m} klavyedeki haline döndürüldü (klavyeye bir şey gönderilmedi).`);
  ciz();
}

// ---------- bölümler ----------

function gorunumSec(g) {
  if (Makro.kayitta()) Makro.kayitDurdur();
  const onceki = d.gorunum;
  d.gorunum = g;
  document.querySelectorAll(".gorunum-sekmeleri button").forEach((b) => b.classList.toggle("secili", b.dataset.gorunum === g));
  for (const ad of ["isik", "efekt", "makro", "ayar"]) $("gorunum-" + ad).classList.toggle("gizli", g !== ad);
  // Efektler açıkken canlı mod duraklar (yoksa efekti örter); Işık'a dönünce istenmişse geri gelir.
  if (g === "efekt") {
    if (d.canli) canliDuraklat();
    Efekt.goster();
  } else if (onceki === "efekt") {
    Efekt.gizle();
    if (localStorage.getItem("canli") === "1" && d.firmware === "qmk" && !d.canli) canliAyarla(true);
  }
}

// ---------- arka plan (tepsi, Windows açılışı) ----------

/** Pencere tepsiye inince canlı önizleme duraklar (isteği değişmez); açılınca geri gelir. */
function pencereDegisti(acik) {
  d.pencereAcik = acik;
  if (!acik) {
    if (d.gorunum === "efekt") Efekt.gizle();
    if (d.canli) canliDuraklat();
    return;
  }
  if (d.gorunum === "efekt") Efekt.goster();
  else if (localStorage.getItem("canli") === "1" && d.firmware === "qmk" && !d.canli) canliAyarla(true);
  durumKontrol();
}

async function acilisKur() {
  const kutu = $("acilis");
  try {
    // Başlangıca kendiliğinden eklenmez; kutu işaretlenince eklenir. Durum kayıt defterinden okunur.
    kutu.checked = await invoke("acilis_durumu");
  } catch (e) {
    mesaj(String(e), "hata");
  }
  kutu.addEventListener("change", async () => {
    try {
      await invoke("acilis_ayarla", { acik: kutu.checked });
      localStorage.setItem("acilis", kutu.checked ? "1" : "0");
      mesaj(kutu.checked ? "Program Windows açılınca tepside başlayacak." : "Program Windows'la başlamayacak.", "iyi");
    } catch (e) {
      kutu.checked = !kutu.checked;
      mesaj(String(e), "hata");
    }
  });
}

// ---------- başlangıç ----------

function baslat() {
  olustur();
  HAZIR_RENKLER.forEach((h) => renkKutusu(h, $("hazir-renkler")));
  sonRenkleriCiz();

  document.querySelectorAll(".arac").forEach((b) => (b.onclick = () => aracSec(b.dataset.arac)));
  $("renk").addEventListener("input", (e) => renkSec(hexCoz(e.target.value)));
  $("renk-hex").addEventListener("change", (e) => {
    const c = hexCoz(e.target.value);
    if (c) renkSec(c);
    else e.target.value = hex(d.renk);
  });
  $("hepsini-boya").onclick = () => hepsine(d.renk);
  $("hepsini-sondur").onclick = () => hepsine([0, 0, 0]);
  $("oku").onclick = () => oku();
  $("canli").addEventListener("change", (e) => canliAyarla(e.target.checked));
  $("klavyeye-kaydet").onclick = klavyeyeKaydet;
  $("hepsini-kaydet").onclick = hepsiniKaydet;
  $("yaz").onclick = yaz;
  $("geri-al").onclick = geriAl;
  $("geri-adim").onclick = geriAdim;
  desenleriKur();
  document.querySelectorAll(".gorunum-sekmeleri button").forEach((b) => (b.onclick = () => gorunumSec(b.dataset.gorunum)));
  Makro.kur();
  Efekt.kur();
  Ayar.kur().then(ciz);
  acilisKur();
  window.__TAURI__.event.listen("pencere", (o) => pencereDegisti(o.payload));
  // Windows açılışında (--arka) pencere gizli başlar: canlı önizleme pencere açılınca gelir.
  window.__TAURI__.window
    .getCurrentWindow()
    .isVisible()
    .then((v) => (d.pencereAcik = v))
    .catch(() => {});

  document.addEventListener("keydown", (e) => {
    if (d.gorunum !== "isik") return;
    if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === "z" && e.target.id !== "renk-hex") {
      e.preventDefault();
      geriAdim();
      return;
    }
    if (e.target.tagName === "INPUT" || e.target.tagName === "SELECT" || e.ctrlKey || e.altKey) return;
    const k = e.key.toLowerCase();
    if (k === "b") aracSec("firca");
    else if (k === "e") aracSec("silgi");
    else if (k === "i") aracSec("damlalik");
    else if (setler().includes(Number(k))) {
      d.m = Number(k);
      ciz();
    }
  });

  ciz();
  // İlk durum: firmware'e göre stok okuması ya da bilgisayardaki tasarımlar (firmwareDegisti).
  durumKontrol();
  setInterval(durumKontrol, 5000);
}

baslat();
