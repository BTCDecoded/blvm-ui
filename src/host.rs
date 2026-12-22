//! Shared console host lifecycle used by both the headless CLI (`blvm-ui-next`)
//! and the native Windows desktop app (`commons-node`).

use crate::auth;
use crate::http;
use crate::managed;
use crate::persist;
use crate::settings::Mode;
use crate::state::{poll_tick, stamp_power, LiveState, Shared};
use anyhow::Result;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tokio::task::JoinHandle;
use tokio::time::{interval, Duration};

pub struct RunningHost {
    pub addr: SocketAddr,
    pub state: Shared,
    pub server: JoinHandle<Result<()>>,
}

/// Bind the HTTP listener, boot the managed node agent (if configured), and start the
/// background polling and feed-persistence tasks.
///
/// When `fallback_ephemeral` is `true` and binding `listen` fails with `AddrInUse` on a
/// loopback address, falls back to `127.0.0.1:0` so the desktop app never fails to launch
/// when another local console already holds port 3849.
pub async fn start_host(
    listen: SocketAddr,
    fallback_ephemeral: bool,
    default_mode: Mode,
) -> Result<RunningHost> {
    if let Some(w) = http::lan_listen_warning(listen, http::allowed_hosts_configured()) {
        tracing::warn!("{w}");
    }
    if let Some(w) = auth::lan_auth_warning(listen, auth::process_auth().enabled()) {
        tracing::warn!("{w}");
    }

    let listener = match TcpListener::bind(listen).await {
        Ok(l) => l,
        Err(e)
            if fallback_ephemeral
                && e.kind() == std::io::ErrorKind::AddrInUse
                && listen.ip().is_loopback() =>
        {
            tracing::warn!(
                "port {} is already in use; binding an ephemeral loopback port instead",
                listen.port()
            );
            TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)).await?
        }
        Err(e) => return Err(e.into()),
    };
    let addr = listener.local_addr()?;

    let console = managed::Console::from_process_with_default_mode(default_mode);
    tracing::info!(
        mode = console.eff.mode.as_str(),
        source = console.eff.mode_source,
        setup_done = console.eff.setup_done,
        "console mode"
    );
    {
        let facts = console.local_facts();
        match facts.page_size {
            Some(n) => tracing::info!("page size {n} bytes"),
            None => tracing::info!("page size unknown"),
        }
        if let Some(why) = facts
            .reason
            .as_deref()
            .filter(|_| !facts.runs_here && console.is_managed())
        {
            tracing::warn!("the official node release does not run on this computer: {why}");
        }
    }

    let mut live = LiveState::new(console.initial_rpc());
    live.console = console;
    live.restore(persist::load());
    // The first /api/status already says which mode this is, before the first poll lands.
    stamp_power(&mut live);
    let state: Shared = Arc::new(RwLock::new(live));

    {
        // Adopt a node that outlived the last console, or start one if asked. Does not block serving.
        let state = Arc::clone(&state);
        tokio::spawn(async move { managed::boot(&state).await });
    }
    {
        let state = Arc::clone(&state);
        tokio::spawn(async move {
            let mut tick = interval(Duration::from_secs(1));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tick.tick().await;
                poll_tick(&state).await;
            }
        });
    }
    {
        // Save Latest Blocks history a few seconds after it changes.
        let state = Arc::clone(&state);
        tokio::spawn(async move {
            let mut tick = interval(Duration::from_secs(3));
            loop {
                tick.tick().await;
                let dirty = state.write().await.take_dirty_feeds();
                if let Some(views) = dirty {
                    save_blocking(views).await;
                }
            }
        });
    }

    let serve_state = Arc::clone(&state);
    let server = tokio::spawn(async move { http::serve_listener(listener, serve_state).await });

    Ok(RunningHost { addr, state, server })
}

pub async fn save_all_feeds(state: &Shared) {
    let views = state.write().await.all_feeds();
    save_blocking(views).await;
}

pub async fn save_blocking(views: std::collections::BTreeMap<String, persist::StoredView>) {
    let res = tokio::task::spawn_blocking(move || persist::save(&views)).await;
    if let Ok(Err(e)) = res {
        tracing::warn!("block history: save failed: {e}");
    }
}
