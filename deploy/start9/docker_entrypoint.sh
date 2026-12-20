#!/usr/bin/env bash
set -euo pipefail

DATA_DIR="/data"
CONFIG_FILE="${DATA_DIR}/start9/config.yaml"
mkdir -p "${DATA_DIR}/start9"

# StartOS reads `.backupignore` from the mounted volume. Skip each network's chain
# data folder so backups keep console.json, blvm.toml, installed node records, and logs.
cat > "${DATA_DIR}/.backupignore" <<'EOF'
networks/mainnet/data
networks/testnet4/data
networks/testnet/data
networks/signet/data
networks/regtest/data
EOF

yaml_val() {
  local key="$1"
  local default="${2:-}"
  if [ ! -f "${CONFIG_FILE}" ]; then
    printf '%s' "${default}"
    return
  fi
  local line
  line="$(grep -E "^${key}:" "${CONFIG_FILE}" | head -n 1 || true)"
  if [ -z "${line}" ]; then
    printf '%s' "${default}"
    return
  fi
  local val="${line#*:}"
  val="$(printf '%s' "${val}" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e 's/^"//' -e 's/"$//' -e "s/^'//" -e "s/'$//")"
  if [ -z "${val}" ] || [ "${val}" = "null" ] || [ "${val}" = "~" ]; then
    printf '%s' "${default}"
  else
    printf '%s' "${val}"
  fi
}

NETWORK="$(yaml_val network mainnet)"
NODE_VARIANT="$(yaml_val node-variant blvm)"
CONSOLE_PASS="$(yaml_val console-password '')"
TOR_PROXY="$(yaml_val tor-proxy '')"

export BLVM_UI_LISTEN="0.0.0.0:3849"
export BLVM_UI_MODE="managed"
export BLVM_UI_DATA_ROOT="${DATA_DIR}"
export BLVM_UI_STATE_DIR="${DATA_DIR}"
export BLVM_UI_NETWORK="${NETWORK}"
export BLVM_UI_UPDATES="store"
export BLVM_UI_ALLOWED_HOSTS="*"

if [ -n "${CONSOLE_PASS}" ]; then
  export BLVM_UI_PASSWORD="${CONSOLE_PASS}"
fi

# Seed console.json variant on first start without overwriting existing user config.
if [ ! -f "${DATA_DIR}/console.json" ]; then
  cat > "${DATA_DIR}/console.json" <<EOF
{
  "version": 1,
  "setup_done": false,
  "mode": "managed",
  "network": "${NETWORK}",
  "node_variant": "${NODE_VARIANT}",
  "tor_proxy": $(if [ -n "${TOR_PROXY}" ]; then printf '"%s"' "${TOR_PROXY}"; else printf 'null'; fi),
  "updates": "store"
}
EOF
  chmod 600 "${DATA_DIR}/console.json"
fi

# Write StartOS properties file for the Properties procedure.
cat > "${DATA_DIR}/start9/stats.yaml" <<EOF
version: 2
data:
  Network:
    type: string
    value: "${NETWORK}"
    description: Configured Bitcoin network
    copyable: true
    qr: false
    masked: false
  Node Variant:
    type: string
    value: "${NODE_VARIANT}"
    description: Managed BLVM build flavor (blvm or blvm-minimal)
    copyable: true
    qr: false
    masked: false
  Console Port:
    type: string
    value: "3849"
    description: Internal HTTP port served via StartOS Tor and LAN HTTPS interfaces
    copyable: true
    qr: false
    masked: false
EOF

exec /usr/bin/tini -- /usr/local/bin/blvm-ui-next
