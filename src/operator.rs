//! Operator routes that sit beside the dashboard poll: wallet RPC handoff, the read
//! console, transaction lookup and broadcast, chain repair, and the two address lookups.
//!
//! Writes that change the chain or broadcast a transaction live on dedicated confirmed
//! routes. The free-form `/api/rpc` allowlist never gains those methods.

use crate::rpc;
use crate::state::Shared;
use serde_json::{json, Value};

fn err(code: u16, msg: impl Into<String>) -> (u16, Value) {
    (code, json!({ "ok": false, "error": msg.into() }))
}

fn rpc_message(e: anyhow::Error) -> String {
    let s = e.to_string();
    if let Some(i) = s.find('{') {
        if let Ok(v) = serde_json::from_str::<Value>(&s[i..]) {
            if let Some(m) = v.get("message").and_then(|x| x.as_str()).filter(|m| !m.is_empty()) {
                return m.to_string();
            }
        }
    }
    s
}

async fn rpc_addr(state: &Shared) -> String {
    state.read().await.rpc_addr.clone()
}

async fn call_node(state: &Shared, method: &str, params: Value) -> Result<Value, (u16, Value)> {
    let addr = rpc_addr(state).await;
    if addr.is_empty() || addr == "—" {
        return Err(err(409, "No node RPC address is set."));
    }
    rpc::call_params(&addr, method, params)
        .await
        .map_err(|e| err(502, rpc_message(e)))
}

fn confirmed(body: &Value) -> bool {
    body.get("confirm").and_then(|v| v.as_bool()) == Some(true)
}

fn hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn even_hex(s: &str) -> bool {
    !s.is_empty() && s.len() % 2 == 0 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Dedicated login handoff. Never mixed into `/api/status`, `/api/settings`, or diagnostics.
pub async fn rpc_login_json(state: &Shared) -> (u16, Value) {
    let g = state.read().await;
    let url = if g.rpc_addr.is_empty() || g.rpc_addr == "—" {
        String::new()
    } else {
        format!("http://{}", g.rpc_addr)
    };
    if g.console.is_managed() {
        if let Some(auth) = g.console.rpc_auth() {
            return (
                200,
                json!({
                    "ok": true,
                    "url": url,
                    "user": auth.user,
                    "pass": auth.pass,
                    "cookie": Value::Null,
                }),
            );
        }
        return (
            200,
            json!({
                "ok": true,
                "url": url,
                "user": Value::Null,
                "pass": Value::Null,
                "cookie": Value::Null,
            }),
        );
    }
    let cookie = std::env::var("BLVM_UI_RPC_COOKIE").ok().filter(|p| !p.is_empty());
    let user = std::env::var("BLVM_UI_RPC_USER").ok().filter(|u| !u.is_empty());
    let pass = std::env::var("BLVM_UI_RPC_PASS").ok();
    (
        200,
        json!({
            "ok": true,
            "url": url,
            "user": user,
            "pass": pass,
            "cookie": cookie,
        }),
    )
}

pub async fn rpc_read(state: &Shared, body: &Value) -> (u16, Value) {
    let method = body.get("method").and_then(|v| v.as_str()).unwrap_or("");
    if !rpc::allowed_read(method) {
        return err(400, "method not allowed");
    }
    let params = body.get("params").cloned().unwrap_or(json!([]));
    match call_node(state, method, params).await {
        Ok(result) => (200, json!({ "ok": true, "result": result })),
        Err(e) => e,
    }
}

pub async fn tx_lookup(state: &Shared, body: &Value) -> (u16, Value) {
    let txid = body.get("txid").and_then(|v| v.as_str()).unwrap_or("").trim();
    if !hex64(txid) {
        return err(400, "txid must be 64 hex characters.");
    }
    match call_node(state, "getrawtransaction", json!([txid, true])).await {
        Ok(result) => (200, json!({ "ok": true, "result": result })),
        Err((_, v)) => {
            let msg = v.get("error").and_then(|e| e.as_str()).unwrap_or("Transaction not found");
            (200, json!({ "ok": false, "error": msg }))
        }
    }
}

pub async fn tx_decode(state: &Shared, body: &Value) -> (u16, Value) {
    let hex = body.get("hex").and_then(|v| v.as_str()).unwrap_or("").trim();
    if !even_hex(hex) {
        return err(400, "hex must be an even-length raw transaction.");
    }
    match call_node(state, "decoderawtransaction", json!([hex])).await {
        Ok(result) => (200, json!({ "ok": true, "result": result })),
        Err(e) => e,
    }
}

pub async fn tx_out(state: &Shared, body: &Value) -> (u16, Value) {
    let txid = body.get("txid").and_then(|v| v.as_str()).unwrap_or("").trim();
    let n = body.get("n").and_then(|v| v.as_u64());
    if !hex64(txid) {
        return err(400, "txid must be 64 hex characters.");
    }
    let Some(n) = n else {
        return err(400, "n must be the output index.");
    };
    match call_node(state, "gettxout", json!([txid, n])).await {
        Ok(result) => (200, json!({ "ok": true, "result": result })),
        Err(e) => e,
    }
}

pub async fn tx_broadcast(state: &Shared, body: &Value) -> (u16, Value) {
    if !confirmed(body) {
        return err(400, "Broadcast needs confirm: true.");
    }
    let hex = body.get("hex").and_then(|v| v.as_str()).unwrap_or("").trim();
    if !even_hex(hex) {
        return err(400, "hex must be an even-length signed raw transaction.");
    }
    match call_node(state, "sendrawtransaction", json!([hex])).await {
        Ok(result) => (200, json!({ "ok": true, "txid": result })),
        Err((_, v)) => {
            let msg = v
                .get("error")
                .and_then(|e| e.as_str())
                .unwrap_or("Transaction rejected by mempool policy");
            (200, json!({ "ok": false, "error": msg }))
        }
    }
}

async fn chain_repair(state: &Shared, body: &Value, method: &str) -> (u16, Value) {
    if !confirmed(body) {
        return err(400, format!("{method} needs confirm: true."));
    }
    let hash = body.get("hash").and_then(|v| v.as_str()).unwrap_or("").trim();
    if !hex64(hash) {
        return err(400, "hash must be 64 hex characters.");
    }
    match call_node(state, method, json!([hash])).await {
        Ok(result) => (200, json!({ "ok": true, "result": result })),
        Err((_, v)) => {
            let msg = v.get("error").and_then(|e| e.as_str()).unwrap_or("The node refused that block.");
            (200, json!({ "ok": false, "error": msg }))
        }
    }
}

pub async fn invalidate_block(state: &Shared, body: &Value) -> (u16, Value) {
    chain_repair(state, body, "invalidateblock").await
}

pub async fn reconsider_block(state: &Shared, body: &Value) -> (u16, Value) {
    chain_repair(state, body, "reconsiderblock").await
}

pub async fn address_lookup(state: &Shared, body: &Value) -> (u16, Value) {
    let address = body.get("address").and_then(|v| v.as_str()).unwrap_or("").trim();
    if address.is_empty() {
        return err(400, "address is required.");
    }
    let valid = match call_node(state, "validateaddress", json!([address])).await {
        Ok(v) => v,
        Err(e) => return e,
    };
    match call_node(state, "getaddressinfo", json!([address])).await {
        Ok(info) => (200, json!({ "ok": true, "validate": valid, "info": info })),
        Err((_, v)) => {
            let msg = v
                .get("error")
                .and_then(|e| e.as_str())
                .unwrap_or("address index is not enabled");
            (200, json!({ "ok": false, "validate": valid, "error": msg }))
        }
    }
}

fn module_on(loaded: &[String], disabled: &[String], name: &str) -> bool {
    loaded.iter().any(|n| n == name) && !disabled.iter().any(|n| n == name)
}

/// Named module route: the page never gets a raw node RPC pipe.
pub async fn index_history(state: &Shared, body: &Value) -> (u16, Value) {
    let (loaded, disabled) = {
        let g = state.read().await;
        (g.loaded_modules.clone(), g.console.settings.modules_disabled.clone())
    };
    if !module_on(&loaded, &disabled, "blvm-index") {
        return err(409, "The index module is not loaded.");
    }
    let script = if let Some(s) = body.get("script").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
        if !even_hex(s) {
            return err(400, "script must be even-length hex.");
        }
        s.to_string()
    } else if let Some(address) = body.get("address").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
        match call_node(state, "validateaddress", json!([address])).await {
            Ok(v) => match v.get("scriptPubKey").and_then(|x| x.as_str()) {
                Some(s) if !s.is_empty() => s.to_string(),
                _ => return err(400, "That address is not valid."),
            },
            Err(e) => return e,
        }
    } else {
        return err(400, "script or address is required.");
    };
    match call_node(state, "getscripthistory", json!([script])).await {
        Ok(result) => (200, json!({ "ok": true, "script": script, "result": result })),
        Err((_, v)) => {
            let msg = v.get("error").and_then(|e| e.as_str()).unwrap_or("not indexed yet");
            (200, json!({ "ok": false, "error": msg }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_and_hash_checks() {
        assert!(!confirmed(&json!({})));
        assert!(confirmed(&json!({"confirm": true})));
        assert!(hex64(&"ab".repeat(32)));
        assert!(!hex64("zz"));
        assert!(even_hex("01000000"));
        assert!(!even_hex(""));
        assert!(!even_hex("abc"));
        assert!(!even_hex("zzzz"));
    }
}
