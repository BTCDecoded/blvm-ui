import { types as T } from "../deps.ts";

export const health: T.ExpectedExports.health = {
  async main(effects, duration) {
    if (duration < 5_000) {
      return { result: null, "error-code": [60, "Starting Commons Node…"] };
    }
    try {
      const resp = await effects.fetch("http://blvm-ui.embassy:3849/api/health");
      if (resp.ok) {
        return { result: null };
      }
      return { error: `Health endpoint returned HTTP ${resp.status}` };
    } catch (e) {
      return { error: `Commons Node is not reachable yet: ${String(e)}` };
    }
  },
};
