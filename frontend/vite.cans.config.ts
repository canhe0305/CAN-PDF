import { defineConfig, type Plugin } from "vite";
// oxlint-disable-next-line no-restricted-imports -- Build config runs before workspace aliases are available.
import upstream from "./vite.config";

const SAAS_ONLY_PACKAGES = new Set([
  "posthog-js",
  "@posthog/react",
  "@stripe/stripe-js",
  "@stripe/react-stripe-js",
  "@supabase/supabase-js",
  "@userback/widget",
  "peerjs",
]);

function cansSaasStubPlugin(): Plugin {
  const virtualPrefix = "\0cans-stub:";
  return {
    name: "cans-saas-stub",
    enforce: "pre",
    resolveId(id) {
      if (SAAS_ONLY_PACKAGES.has(id)) {
        return `${virtualPrefix}${id}`;
      }
      return null;
    },
    load(id) {
      if (!id.startsWith(virtualPrefix)) return null;
      return [
        "const noop = () => undefined;",
        "const client = { __loaded: false, init: noop, capture: noop, opt_out_capturing: noop, opt_in_capturing: noop, set_config: noop };",
        "export default client;",
        "export const loadStripe = async () => null;",
        "export const createClient = () => ({});",
      ].join("\n");
    },
  };
}

// A static desktop workspace has no Java classpath to serve pruned fonts from.
export default defineConfig(async (environment) => {
  const config = await upstream({ ...environment, mode: "core" });
  const filteredPlugins = (config.plugins ?? []).filter(
    (plugin) =>
      !(
        plugin &&
        typeof plugin === "object" &&
        "name" in plugin &&
        ["compress-static-copy", "prerender-og"].includes(String(plugin.name))
      ),
  );
  return {
    ...config,
    plugins: [cansSaasStubPlugin(), ...filteredPlugins],
    build: { ...config.build, outDir: "dist-cans" },
  };
});
