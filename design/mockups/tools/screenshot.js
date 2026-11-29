// Render the mockups to PNG with the pre-installed Playwright Chromium.
// usage: node design/mockups/tools/screenshot.js <outdir> [scale] [page[:theme][@WxH] ...]
const { chromium } = require("playwright");
const path = require("path");

const root = path.resolve(__dirname, "..");
const [outDir, scaleArg, ...pages] = process.argv.slice(2);
const scale = Number(scaleArg || 2);
const all = pages.length ? pages : [
  "workshop", "workshop:light", "prepare", "preview+sheet=0", "preview", "printer", "onboarding", "filament", "mobile@390x844",
];

(async () => {
  const browser = await chromium.launch();
  for (const spec of all) {
    // spec: name[:theme][+query=value][@WxH]
    const m = spec.match(/^([\w-]+)(?::(\w+))?(?:\+(\w+)=(\w+))?(?:@(\d+)x(\d+))?$/);
    const [, name, theme, qk, qv, w, h] = m;
    const ctx = await browser.newContext({ viewport: { width: Number(w || 1440), height: Number(h || 900) }, deviceScaleFactor: scale });
    const page = await ctx.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (msg) => msg.type() === "error" && errors.push(msg.text()));
    const params = new URLSearchParams();
    if (theme) params.set("theme", theme);
    if (qk) params.set(qk, qv);
    await page.goto("file://" + path.join(root, name + ".html") + "?" + params);
    await page.waitForTimeout(300);
    const file = path.join(outDir, name + (theme ? "-" + theme : "") + (qk ? "-" + qk + qv : "") + ".png");
    await page.screenshot({ path: file });
    console.log(file, errors.length ? "ERRORS: " + errors.join(" | ") : "ok");
    await ctx.close();
  }
  await browser.close();
})();
