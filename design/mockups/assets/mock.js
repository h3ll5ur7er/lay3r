/* Mockup helpers: icons, generated art, theme switch, small charts. No framework on purpose. */
(function () {
  const q = new URLSearchParams(location.search);
  if (q.get("theme") === "light") document.documentElement.dataset.theme = "light";
  if (q.get("sheet") === "0") document.documentElement.classList.add("no-sheet");

  const LOGO =
    '<svg viewBox="0 0 34 34" fill="none" aria-label="lay3r">' +
    '<rect x="5" y="24" width="24" height="4.2" rx="2.1" fill="var(--text)"/>' +
    '<rect x="8" y="17.6" width="18" height="4.2" rx="2.1" fill="var(--text)" opacity=".72"/>' +
    '<rect x="11" y="11.2" width="12" height="4.2" rx="2.1" fill="var(--text)" opacity=".46"/>' +
    '<rect x="14" y="4.8" width="6" height="4.2" rx="2.1" fill="var(--hot)"/></svg>';

  function icon(name) {
    const inner = (window.ICONS || {})[name];
    if (!inner) return "";
    return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">' + inner + "</svg>";
  }

  function hydrate(root) {
    root.querySelectorAll("[data-icon]").forEach((el) => {
      el.classList.add("icon");
      el.innerHTML = icon(el.dataset.icon);
    });
    root.querySelectorAll("[data-art]").forEach((el) => {
      el.innerHTML = (window.ART || {})[el.dataset.art] || "";
    });
    root.querySelectorAll("[data-logo]").forEach((el) => (el.innerHTML = LOGO));
    root.querySelectorAll("[data-spark]").forEach(spark);
  }

  /* temperature/line chart: data-spark="target,len,seed,noise" */
  function spark(el) {
    const [target, len, seed, noise, warm] = el.dataset.spark.split(",").map(Number);
    const w = el.clientWidth || 300, h = el.clientHeight || 80;
    let s = seed || 1;
    const rnd = () => ((s = (s * 9301 + 49297) % 233280) / 233280 - 0.5);
    const pts = [];
    for (let i = 0; i < len; i++) {
      const t = i / (len - 1);
      const ramp = warm ? Math.min(1, t / warm) : 1;
      const v = 22 + (target - 22) * (1 - Math.pow(1 - ramp, 3)) + rnd() * noise;
      pts.push(v);
    }
    const max = target * 1.12, min = 15;
    const xy = pts.map((v, i) => [(i / (len - 1)) * w, h - ((v - min) / (max - min)) * h]);
    const d = xy.map((p, i) => (i ? "L" : "M") + p[0].toFixed(1) + "," + p[1].toFixed(1)).join(" ");
    const ty = h - ((target - min) / (max - min)) * h;
    el.innerHTML =
      `<svg viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" preserveAspectRatio="none">` +
      `<defs><linearGradient id="g${seed}" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="${el.dataset.color}" stop-opacity=".28"/><stop offset="1" stop-color="${el.dataset.color}" stop-opacity="0"/></linearGradient></defs>` +
      `<line x1="0" x2="${w}" y1="${ty}" y2="${ty}" stroke="var(--hairline-strong)" stroke-dasharray="3 4"/>` +
      `<path d="${d} L${w},${h} L0,${h} Z" fill="url(#g${seed})"/>` +
      `<path d="${d}" fill="none" stroke="${el.dataset.color}" stroke-width="1.6" stroke-linejoin="round"/>` +
      `<circle cx="${xy[xy.length - 1][0] - 1}" cy="${xy[xy.length - 1][1]}" r="3" fill="${el.dataset.color}"/></svg>`;
  }

  window.mock = { icon, hydrate };
  document.addEventListener("DOMContentLoaded", () => hydrate(document));
})();
