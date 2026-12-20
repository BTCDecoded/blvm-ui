# Commons Node on StartOS

Commons Node runs and monitors a **Bitcoin Commons** node (`BLVM Standard` or `BLVM Minimal`) directly on your StartOS server.

## First-Run Setup

1. Open **Config** in StartOS to pick your network (`mainnet`, `testnet4`, `signet`, or `regtest`), node flavor (`blvm` or `blvm-minimal`), and optional console password or Tor SOCKS5 proxy.
2. Start the service and click **Launch UI**.
3. Follow the one-minute setup wizard to download and SHA-256 verify the official BLVM binary, choose full or pruned storage, and begin syncing.

## Updates

App updates are delivered through StartOS package updates (`BLVM_UI_UPDATES=store`). Inside the console you can still install the initial BLVM node binary or switch between `BLVM Standard` and `BLVM Minimal`.

## Backups

StartOS backups preserve `/data` except each network's chain data folder (`networks/<network>/data`). Console settings, the installed node program record, `blvm.toml`, and logs stay in the backup. Chain state is re-synced from the Bitcoin network after a restore.
