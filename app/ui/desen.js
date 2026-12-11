"use strict";

// Desen hesapları: gradyan, gökkuşağı, temalar, tuş grupları.
// Saf fonksiyonlar, DOM'a dokunmaz. main.js kullanır; Node ile de test edilebilir.
// Hiçbiri klavyeye bir şey göndermez: sadece ekrandaki düzeni değiştirir, yazma yine "Klavyeye yaz" ile.

const Desen = (() => {
  // ---------- renk ----------

  // sRGB <-> OKLab (Björn Ottosson). Gradyanda ara renkler grileşmesin diye OKLab'da karıştırılır.
  const lineer = (c) => {
    c /= 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  const gama = (c) => {
    const v = c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055;
    return Math.round(Math.min(1, Math.max(0, v)) * 255);
  };

  function oklab([r, g, b]) {
    r = lineer(r);
    g = lineer(g);
    b = lineer(b);
    const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    return [
      0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
      1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
      0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ];
  }

  function srgb([L, a, b]) {
    const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
    const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
    const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
    return [
      gama(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
      gama(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
      gama(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
    ];
  }

  /** Durak renkleri boyunca t (0-1) noktasındaki renk. Duraklar eşit aralıklı. */
  function karisim(duraklar, t) {
    if (duraklar.length === 1) return duraklar[0].slice();
    const x = Math.min(1, Math.max(0, t)) * (duraklar.length - 1);
    const i = Math.min(duraklar.length - 2, Math.floor(x));
    const f = x - i;
    const a = oklab(duraklar[i]);
    const b = oklab(duraklar[i + 1]);
    return srgb(a.map((v, k) => v + (b[k] - v) * f));
  }

  /** HSV -> RGB; h derece, s ve v 0-1. */
  function hsv(h, s = 1, v = 1) {
    const hh = (((h % 360) + 360) % 360) / 60;
    const c = v * s;
    const x = c * (1 - Math.abs((hh % 2) - 1));
    const m = v - c;
    const [r, g, b] =
      hh < 1 ? [c, x, 0] : hh < 2 ? [x, c, 0] : hh < 3 ? [0, c, x] : hh < 4 ? [0, x, c] : hh < 5 ? [x, 0, c] : [c, 0, x];
    return [r, g, b].map((k) => Math.round((k + m) * 255));
  }

  const hexCoz = (h) => [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));

  // ---------- konum ----------

  const YONLER = [
    ["yatay", "Soldan sağa"],
    ["dikey", "Yukarıdan aşağı"],
    ["capraz", "Çapraz"],
    ["merkez", "Ortadan dışa"],
  ];

  /**
   * Her tuşun yön boyunca konumu, 0-1 aralığına yayılmış.
   * tuslar: [{ led, x, y }] (tuş merkezi, birim u). Dönen: Map(led -> t).
   */
  function konumlar(tuslar, yon) {
    const ox = tuslar.reduce((t, k) => t + k.x, 0) / (tuslar.length || 1);
    const oy = tuslar.reduce((t, k) => t + k.y, 0) / (tuslar.length || 1);
    const deger = (k) => {
      if (yon === "dikey") return k.y;
      // Klavye yaklaşık 22,5 × 6,25 u. Çapraz için y, x ile aynı ağırlıkta olsun diye ölçeklenir.
      if (yon === "capraz") return k.x + k.y * 3.6;
      if (yon === "merkez") return Math.hypot(k.x - ox, (k.y - oy) * 2);
      return k.x;
    };
    const v = tuslar.map(deger);
    const min = Math.min(...v);
    const max = Math.max(...v);
    const aralik = max - min || 1;
    return new Map(tuslar.map((k, i) => [k.led, (v[i] - min) / aralik]));
  }

  // ---------- desenler ----------

  /** Gradyan: Map(led -> rgb). duraklar: [[r, g, b], ...] */
  function gradyan(tuslar, yon, duraklar) {
    const t = konumlar(tuslar, yon);
    return new Map([...t].map(([led, x]) => [led, karisim(duraklar, x)]));
  }

  /**
   * Gökkuşağı: Map(led -> rgb). Tek turda kırmızıdan mora (300°) gider; uçlar aynı renk olmasın diye
   * tam 360° değil. `tur` > 1 ise her ek tur 360° ekler. `kaydir` başlangıç tonunu (derece) çevirir.
   */
  function gokkusagi(tuslar, yon, tur = 1, kaydir = 0) {
    const t = konumlar(tuslar, yon);
    const aci = 300 + 360 * (tur - 1);
    return new Map([...t].map(([led, x]) => [led, hsv(kaydir + x * aci)]));
  }

  // Hazır temalar (seçili yönde gradyan). LED'ler koyu renkleri iyi göstermiyor; bu yüzden hepsi parlak renkler.
  const TEMALAR = [
    { ad: "Okyanus", duraklar: ["0020ff", "0090ff", "00ffe0"] },
    { ad: "Gün batımı", duraklar: ["8000ff", "ff0060", "ff8000"] },
    { ad: "Ateş", duraklar: ["ffd000", "ff5000", "ff0000"] },
    { ad: "Orman", duraklar: ["00ff40", "a0ff00", "00ff90"] },
    { ad: "Neon", duraklar: ["ff00c8", "00e5ff"] },
    { ad: "Buz", duraklar: ["ffffff", "60d0ff", "0040ff"] },
    { ad: "Lav", duraklar: ["ffb000", "ff2000", "ff0080"] },
    { ad: "Mor gece", duraklar: ["ff00ff", "8000ff", "2000ff"] },
  ].map((t) => ({ ...t, duraklar: t.duraklar.map(hexCoz) }));

  // Tuş grupları (LED numaraları, bkz. main.js TUSLAR).
  const aralik = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
  const GRUPLAR = [
    ["WASD", [42, 61, 62, 63]],
    ["Ok tuşları", [95, 114, 115, 116]],
    ["F1-F12", aralik(1, 12)],
    ["Sayılar", aralik(21, 30)],
    ["Harfler", [...aralik(41, 52), ...aralik(61, 71), ...aralik(82, 90)]],
    ["Numpad", [37, 38, 39, 107, 57, 58, 59, 110, 77, 78, 79, 97, 98, 99, 109, 118, 119]],
    ["Kontrol tuşları", [0, 33, 40, 60, 73, 80, 93, 100, 101, 102, 103, 104, 105, 106, 108]],
    ["Gezinme", [14, 15, 16, 34, 35, 36, 54, 55, 56]],
  ];

  return { karisim, hsv, konumlar, gradyan, gokkusagi, YONLER, TEMALAR, GRUPLAR };
})();

if (typeof module !== "undefined") module.exports = Desen;
