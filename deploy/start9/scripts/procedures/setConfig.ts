import { types as T, YAML } from "../deps.ts";

export const setConfig: T.ExpectedExports.setConfig = async (effects, input) => {
  await effects.createDir({ path: "start9", volumeId: "main" });
  await effects.writeFile({
    path: "start9/config.yaml",
    volumeId: "main",
    toWrite: YAML.stringify(input),
  });
  return {
    result: {
      signal: "SIGTERM",
      "depends-on": {},
    },
  };
};
