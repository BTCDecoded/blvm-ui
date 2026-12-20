import { types as T } from "../deps.ts";

export const getConfig: T.ExpectedExports.getConfig = async (effects) => {
  const spec = {
    network: {
      type: "enum",
      name: "Bitcoin Network",
      description: "Which Bitcoin network the managed BLVM node connects to.",
      values: ["mainnet", "testnet4", "signet", "testnet", "regtest"],
      "value-names": {
        mainnet: "Mainnet",
        testnet4: "Testnet4",
        signet: "Signet",
        testnet: "Testnet3",
        regtest: "Regtest",
      },
      default: "mainnet",
    },
    "node-variant": {
      type: "enum",
      name: "BLVM Node Flavor",
      description:
        "Standard BLVM includes full module and RPC features. BLVM Minimal is the hardened reduced-surface consensus build.",
      values: ["blvm", "blvm-minimal"],
      "value-names": {
        blvm: "BLVM (Standard)",
        "blvm-minimal": "BLVM Minimal (Hardened)",
      },
      default: "blvm",
    },
    "tor-proxy": {
      type: "string",
      name: "Tor SOCKS5 Proxy (Optional)",
      description: "Optional proxy URL (e.g. socks5h://127.0.0.1:9050) for outbound node traffic.",
      nullable: true,
      default: null,
    },
    "console-password": {
      type: "string",
      name: "Console Password (Optional)",
      description: "Optional password required to unlock the Commons Node web UI.",
      nullable: true,
      masked: true,
      default: null,
    },
  } as const;

  const existing = await effects
    .readFile({ path: "start9/config.yaml", volumeId: "main" })
    .catch(() => null);

  return {
    result: {
      config: existing ? (await import("../deps.ts")).YAML.parse(existing) : undefined,
      spec,
    },
  };
};
