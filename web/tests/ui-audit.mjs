// Headless Playwright UI/UX QA audit against mock/server.mjs.
// Checks every route and key scenarios at desktop (1440x900) and mobile (390x844)
// for runtime/console errors, 4xx/5xx API calls, horizontal overflow, empty SVGs,
// unlabeled visible controls, and interactive operator flows.
//
//   npm run build && npm run audit:ui

import { spawn } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import net from "node:net";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const HERE = dirname(fileURLToPath(import.meta.url));
const MOCK_SERVER = join(HERE, "..", "mock", "server.mjs");

function findBrowser() {
  if (process.env.BROWSER_PATH) return process.env.BROWSER_PATH;
  const candidates = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "/usr/bin/brave",
  ];
  const pw = join(homedir(), "Library/Caches/ms-playwright");
  if (existsSync(pw)) {
    for (const d of readdirSync(pw).filter((x) => x.startsWith("chromium-"))) {
      candidates.push(join(pw, d, "chrome-mac/Chromium.app/Contents/MacOS/Chromium"));
    }
  }
  const hit = candidates.find((p) => existsSync(p));
  if (!hit) throw new Error("No Chromium-family browser found. Set BROWSER_PATH.");
  return hit;
}

function freePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.listen(0, "127.0.0.1", () => {
      const addr = srv.address();
      srv.close(() => resolve(addr.port));
    });
    srv.on("error", reject);
  });
}

const PAGES = [
  "#home",
  "#insights",
  "#network",
  "#rpc",
  "#tx",
  "#address",
  "#index",
  "#mining",
  "#logs",
  "#settings/node",
  "#settings/network",
  "#settings/chain",
  "#settings/modules",
  "#settings/console",
];

const SCENARIO_CASES = [
  ["first-run", "#home"],
  ["managed-stopped", "#settings/node"],
  ["managed-crashed", "#settings/node"],
  ["update-available", "#settings/node"],
  ["managed-running", "#home"],
];

const VIEWPORTS = [
  { name: "desktop", width: 1440, height: 900 },
  { name: "mobile", width: 390, height: 844 },
];

async function auditDom(page) {
  return page.evaluate(() => {
    const docOver = document.documentElement.scrollWidth - window.innerWidth;
    const main = document.querySelector("main");
    const mainOver = main ? main.scrollWidth - main.clientWidth : 0;
    const emptySvgs = [...document.querySelectorAll("svg")].filter((s) => s.children.length === 0).length;
    const unlabeledBtns = [...document.querySelectorAll("button")]
      .filter((b) => {
        if (b.offsetParent === null) return false;
        const text = (b.innerText || b.textContent || "").trim();
        const aria = (b.getAttribute("aria-label") || b.getAttribute("aria-labelledby") || "").trim();
        return !text && !aria;
      })
      .map((b) => b.outerHTML.slice(0, 120));
    const unlabeledInputs = [...document.querySelectorAll("input, select, textarea")]
      .filter((el) => {
        if (el.offsetParent === null || el.type === "radio" || el.type === "checkbox") return false;
        const id = el.id;
        const hasLabel = id && document.querySelector(`label[for="${CSS.escape(id)}"]`);
        const aria = el.getAttribute("aria-label") || el.getAttribute("aria-labelledby");
        return !hasLabel && !aria;
      })
      .map((el) => el.outerHTML.slice(0, 120));
    return { docOver, mainOver, emptySvgs, unlabeledBtns, unlabeledInputs };
  });
}

const port = await freePort();
const base = `http://127.0.0.1:${port}`;
const mock = spawn(process.execPath, [MOCK_SERVER], {
  env: { ...process.env, MOCK_PORT: String(port), MOCK_BLOCK_SECS: "0", MOCK_SCENARIO: "modules" },
  stdio: ["ignore", "pipe", "pipe"],
});

try {
  await new Promise((ok, fail) => {
    mock.stdout.on("data", (b) => String(b).includes("mock console on") && ok());
    mock.on("exit", (c) => fail(new Error(`mock server exited (${c})`)));
  });

  const browser = await chromium.launch({ executablePath: findBrowser(), headless: true });
  const findings = [];

  for (const vp of VIEWPORTS) {
    const ctx = await browser.newContext({ viewport: { width: vp.width, height: vp.height } });
    const page = await ctx.newPage();
    const errs = [];
    const badRes = [];
    page.on("pageerror", (e) => errs.push(`pageerror: ${e.message}`));
    page.on("console", (m) => {
      if (m.type() === "error") errs.push(`console.error: ${m.text()}`);
    });
    page.on("response", (r) => {
      if (r.status() >= 400 && r.url().includes("/api/")) {
        badRes.push(`${r.status()} ${new URL(r.url()).pathname}`);
      }
    });

    await fetch(`${base}/__mock?scenario=modules&show_logs=1&live=0`);
    for (const hash of PAGES) {
      errs.length = 0;
      badRes.length = 0;
      await page.goto(`${base}/${hash}`, { waitUntil: "networkidle" });
      await page.waitForTimeout(250);
      const a = await auditDom(page);
      if (errs.length || badRes.length || a.docOver > 1 || a.mainOver > 1 || a.emptySvgs || a.unlabeledBtns.length || a.unlabeledInputs.length) {
        findings.push({ vp: vp.name, scenario: "modules", hash, errs: [...errs], badRes: [...badRes], ...a });
      }
    }

    for (const [sc, hash] of SCENARIO_CASES) {
      errs.length = 0;
      badRes.length = 0;
      await fetch(`${base}/__mock?scenario=${sc}&live=0`);
      await page.goto(`${base}/${hash}`, { waitUntil: "networkidle" });
      await page.waitForTimeout(250);
      const a = await auditDom(page);
      if (errs.length || badRes.length || a.docOver > 1 || a.mainOver > 1 || a.emptySvgs || a.unlabeledBtns.length || a.unlabeledInputs.length) {
        findings.push({ vp: vp.name, scenario: sc, hash, errs: [...errs], badRes: [...badRes], ...a });
      }
    }

    if (vp.name === "desktop") {
      errs.length = 0;
      badRes.length = 0;
      await fetch(`${base}/__mock?scenario=modules&show_logs=1&live=0`);

      await page.goto(`${base}/#insights`, { waitUntil: "networkidle" });
      const homeCurrent = await page.getAttribute('nav[aria-label="Primary"] button[aria-label="Home"]', "aria-current");
      if (homeCurrent !== "page") {
        findings.push({ vp: vp.name, scenario: "interactive", hash: "#insights", errs: [`Expected Home nav active on #insights, got ${homeCurrent}`] });
      }

      await page.goto(`${base}/#rpc`, { waitUntil: "networkidle" });
      await page.selectOption("#rpc-method", "getblockhash");
      const rpcParams = await page.inputValue("#rpc-params");
      if (rpcParams !== "[0]") {
        findings.push({ vp: vp.name, scenario: "interactive", hash: "#rpc", errs: [`Expected #rpc-params to update to [0], got ${rpcParams}`] });
      }
      await page.selectOption("#rpc-method", "getblockchaininfo");
      await page.click('button:has-text("Call")');
      await page.waitForSelector("pre.ui-code-scroll");

      await page.goto(`${base}/#tx`, { waitUntil: "networkidle" });
      await page.fill("#tx-vout", "2");

      await page.goto(`${base}/#settings/chain`, { waitUntil: "networkidle" });
      await page.fill("#dbcache", "512");
      await page.fill("#mempool", "300");

      await page.goto(`${base}/#settings/network`, { waitUntil: "networkidle" });
      await page.fill("#max-peers", "64");

      await page.goto(`${base}/#settings/console`, { waitUntil: "networkidle" });
      await page.click('button:has-text("Reveal wallet RPC login")');
      await page.waitForSelector('button:has-text("Hide wallet RPC login")');

      await page.goto(`${base}/#network`, { waitUntil: "networkidle" });
      await page.click('table button:has-text("Block")');
      await page.waitForSelector("dialog[open]");
      await page.click('dialog[open] button:has-text("Cancel")');

      if (errs.length || badRes.length) {
        findings.push({ vp: vp.name, scenario: "interactive", hash: "desktop-flows", errs: [...errs], badRes: [...badRes] });
      }
    }

    await ctx.close();
  }

  await browser.close();

  if (findings.length > 0) {
    console.error("UI audit findings:\n" + JSON.stringify(findings, null, 2));
    process.exit(1);
  }
  console.log(`UI audit passed: ${PAGES.length} routes + ${SCENARIO_CASES.length} scenarios across ${VIEWPORTS.length} viewports (0 findings).`);
} finally {
  mock.kill("SIGTERM");
}
