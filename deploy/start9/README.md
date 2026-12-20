# Commons Node — StartOS (`.s9pk`) Packaging

This directory contains the local StartOS 0.3.5 package wrapper for **Commons Node** (`blvm-ui`).

> **Status:** Local packaging for sideloading and testing. Not yet submitted to the official Start9 Community Registry.

## Prerequisites

- Docker with `buildx`
- `start-sdk` (`embassy-sdk`)
- `deno`
- `yq`

## Build and Verify Locally

```bash
cd deploy/start9
make
```

This builds `docker-images/x86_64.tar` and `docker-images/aarch64.tar` from `ghcr.io/btcdecoded/blvm-ui:<version>`, bundles the StartOS Deno procedures (`getConfig`, `setConfig`, `healthChecks`, `properties`, `migrations`), packs `blvm-ui.s9pk`, and runs `start-sdk verify s9pk blvm-ui.s9pk`.

## Sideload onto a StartOS Server

```bash
start-cli package install blvm-ui.s9pk
```
