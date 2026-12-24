import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "..", "..");
const binPath =
  process.env.BLVM_UI_BIN ||
  path.join(repoRoot, "target", "debug", process.platform === "win32" ? "blvm-ui-next.exe" : "blvm-ui-next");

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

async function waitForHealth(baseUrl, timeoutMs = 10000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const r = await fetch(`${baseUrl}/api/health`);
      if (r.ok) return;
    } catch {
      // Not listening yet.
    }
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`Console did not answer /api/health within ${timeoutMs}ms`);
}

test("real host E2E: auth, modules, privacy settings, diagnostics, mining, and built web assets", async () => {
  assert.ok(fs.existsSync(binPath), `Missing Rust binary at ${binPath} (run cargo build first)`);
  const distIndex = path.join(repoRoot, "web", "dist", "index.html");
  assert.ok(fs.existsSync(distIndex), `Missing built frontend at ${distIndex} (run npm run build first)`);

  const port = await freePort();
  const baseUrl = `http://127.0.0.1:${port}`;
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "blvm-ui-e2e-"));
  const password = "e2e-console-password";

  const child = spawn(binPath, [], {
    cwd: repoRoot,
    env: {
      ...process.env,
      BLVM_UI_LISTEN: `127.0.0.1:${port}`,
      BLVM_UI_STATE_DIR: path.join(tmpDir, "state"),
      BLVM_UI_DATA_ROOT: path.join(tmpDir, "data"),
      BLVM_UI_MODE: "managed",
      BLVM_UI_PASSWORD: password,
      BLVM_UI_MODULE_DOWNLOAD: "0",
      BLVM_UI_WEB_DIR: path.join(repoRoot, "web", "dist"),
    },
    stdio: ["ignore", "pipe", "pipe"],
  });

  try {
    await waitForHealth(baseUrl);

    // 1. Built HTML is served with frame-denial headers.
    const pageRes = await fetch(`${baseUrl}/`);
    assert.equal(pageRes.status, 200);
    assert.equal(pageRes.headers.get("x-frame-options"), "DENY");
    assert.equal(pageRes.headers.get("content-security-policy"), "frame-ancestors 'none'");
    const html = await pageRes.text();
    assert.ok(html.includes("<div") || html.includes("<!doctype html"), "HTML shell returned");

    // 2. Auth gates /api/status while leaving /api/health and /api/auth/status accessible.
    const auth0 = await (await fetch(`${baseUrl}/api/auth/status`)).json();
    assert.deepEqual(auth0, { required: true, authenticated: false });
    assert.equal((await fetch(`${baseUrl}/api/status`)).status, 401);

    // 3. Sign in and capture the HttpOnly session cookie.
    const badLogin = await fetch(`${baseUrl}/api/auth/login`, {
      method: "POST",
      headers: { "content-type": "application/json", "x-blvm-ui": "1" },
      body: JSON.stringify({ password: "wrong" }),
    });
    assert.equal(badLogin.status, 401);

    const loginRes = await fetch(`${baseUrl}/api/auth/login`, {
      method: "POST",
      headers: { "content-type": "application/json", "x-blvm-ui": "1" },
      body: JSON.stringify({ password }),
    });
    assert.equal(loginRes.status, 200);
    const setCookie = loginRes.headers.get("set-cookie") || "";
    assert.ok(setCookie.includes("HttpOnly") && setCookie.includes("SameSite=Strict"), setCookie);
    const cookie = setCookie.split(";")[0];
    const authHeaders = { cookie };
    const postHeaders = { "content-type": "application/json", "x-blvm-ui": "1", cookie };

    // 4. Authenticated /api/status succeeds.
    const statusRes = await fetch(`${baseUrl}/api/status`, { headers: authHeaders });
    assert.equal(statusRes.status, 200);
    const snap = await statusRes.json();
    assert.equal(snap.mode, "managed");

    // 5. Modules install -> sidebar page -> disable -> remove.
    const mods0 = await (await fetch(`${baseUrl}/api/modules`, { headers: authHeaders })).json();
    assert.ok(Array.isArray(mods0.index) && mods0.index.length >= 5);

    const inst = await fetch(`${baseUrl}/api/modules/install`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ name: "blvm-stratum-v2" }),
    });
    assert.equal(inst.status, 200);
    const snapWithMod = await (await fetch(`${baseUrl}/api/status`, { headers: authHeaders })).json();
    assert.deepEqual(snapWithMod.modules_pages, ["mining"]);

    const dis = await fetch(`${baseUrl}/api/modules/disable`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ name: "blvm-stratum-v2" }),
    });
    assert.equal(dis.status, 200);
    const rem = await fetch(`${baseUrl}/api/modules/remove`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ name: "blvm-stratum-v2" }),
    });
    assert.equal(rem.status, 200);

    // 6. Privacy & P2P settings + Diagnostics export redaction.
    const saveRes = await fetch(`${baseUrl}/api/settings`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({
        p2p_listen: false,
        max_peers: 24,
        tor_proxy: "socks5h://127.0.0.1:9050",
        self_advertise: false,
        child_env: { API_SECRET_KEY: "do-not-leak" },
      }),
    });
    assert.equal(saveRes.status, 200);
    const saved = await saveRes.json();
    assert.equal(saved.p2p_listen, false);
    assert.equal(saved.max_peers, 24);
    assert.equal(saved.tor_proxy, "socks5h://127.0.0.1:9050");

    const diagRes = await fetch(`${baseUrl}/api/diagnostics?download=1`, { headers: authHeaders });
    assert.equal(diagRes.status, 200);
    assert.ok((diagRes.headers.get("content-disposition") || "").includes("blvm-ui-diagnostics.json"));
    const diag = await diagRes.json();
    assert.equal(diag.settings.child_env.API_SECRET_KEY, "<redacted>");

    // 7. Mining and Block inspector endpoints respond cleanly.
    const mining = await (await fetch(`${baseUrl}/api/mining`, { headers: authHeaders })).json();
    assert.ok(Array.isArray(mining.modules) && mining.modules.length >= 2);
    const badBlock = await fetch(`${baseUrl}/api/block?hash=invalid`, { headers: authHeaders });
    assert.equal(badBlock.status, 400);

    // 8. Operator endpoints: RPC login isolation, read allowlist, confirmation gates, and advanced knobs.
    const rpcLoginRes = await fetch(`${baseUrl}/api/rpc/login`, { headers: authHeaders });
    assert.equal(rpcLoginRes.status, 200);
    const rpcLogin = await rpcLoginRes.json();
    assert.equal(rpcLogin.ok, true);
    assert.equal(diag.rpc_pass, undefined);

    for (const blockedMethod of ["stop", "sendrawtransaction", "invalidateblock", "reconsiderblock", "addnode"]) {
      const r = await fetch(`${baseUrl}/api/rpc/read`, {
        method: "POST",
        headers: postHeaders,
        body: JSON.stringify({ method: blockedMethod, params: [] }),
      });
      assert.equal(r.status, 400, `read console must refuse ${blockedMethod}`);
    }

    const badTxid = await fetch(`${baseUrl}/api/tx`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ txid: "z".repeat(64) }),
    });
    assert.equal(badTxid.status, 400);

    const badTxOut = await fetch(`${baseUrl}/api/tx/out`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ txid: "a".repeat(64), n: -1 }),
    });
    assert.equal(badTxOut.status, 400);

    const unconfirmedBroadcast = await fetch(`${baseUrl}/api/tx/broadcast`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ hex: "01000000" }),
    });
    assert.equal(unconfirmedBroadcast.status, 400);

    const unconfirmedInv = await fetch(`${baseUrl}/api/chain/invalidate`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ hash: "a".repeat(64) }),
    });
    assert.equal(unconfirmedInv.status, 400);

    const badReconsiderHash = await fetch(`${baseUrl}/api/chain/reconsider`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ hash: "not-hex", confirm: true }),
    });
    assert.equal(badReconsiderHash.status, 400);

    const emptyAddr = await fetch(`${baseUrl}/api/address`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ address: "   " }),
    });
    assert.equal(emptyAddr.status, 400);

    const unloadedIdx = await fetch(`${baseUrl}/api/modules/blvm-index/history`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ script: "51" }),
    });
    assert.equal(unloadedIdx.status, 409);

    const advSave = await fetch(`${baseUrl}/api/settings`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({
        dbcache_mb: 1024,
        max_mempool_mb: 256,
        added_nodes: ["127.0.0.1:8333"],
      }),
    });
    assert.equal(advSave.status, 200);
    const advSaved = await advSave.json();
    assert.equal(advSaved.dbcache_mb, 1024);
    assert.equal(advSaved.max_mempool_mb, 256);
    assert.deepEqual(advSaved.added_nodes, ["127.0.0.1:8333"]);

    const badAdv = await fetch(`${baseUrl}/api/settings`, {
      method: "POST",
      headers: postHeaders,
      body: JSON.stringify({ dbcache_mb: 0 }),
    });
    assert.equal(badAdv.status, 400);

    // 9. Sign out clears cookie.
    const outRes = await fetch(`${baseUrl}/api/auth/logout`, {
      method: "POST",
      headers: postHeaders,
      body: "{}",
    });
    assert.equal(outRes.status, 200);
    assert.ok((outRes.headers.get("set-cookie") || "").includes("Max-Age=0"));
  } finally {
    child.kill("SIGTERM");
    await new Promise((r) => child.once("exit", r));
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});
