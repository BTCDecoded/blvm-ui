import { types as T } from "../deps.ts";

export const migration: T.ExpectedExports.migration = async (_effects, version, ...args) => {
  const direction = args[0] ?? "from";
  return {
    result: {
      configured: true,
      message: `Commons Node migration (${direction} ${version}) completed with no data format changes required.`,
    },
  };
};
