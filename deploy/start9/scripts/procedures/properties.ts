import { types as T, YAML } from "../deps.ts";

export const properties: T.ExpectedExports.properties = async (effects) => {
  const raw = await effects
    .readFile({ path: "start9/stats.yaml", volumeId: "main" })
    .catch(() => null);
  if (!raw) {
    return {
      result: {
        version: 2,
        data: {},
      },
    };
  }
  return {
    result: YAML.parse(raw) as T.Properties,
  };
};
