import fs from "node:fs/promises";
import path from "node:path";
import { defineConfig, type Plugin, type PluginOption } from "vite";
import { viteStaticCopy } from "vite-plugin-static-copy";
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

const KEEP_LOCALES = new Set(["en-US", "en-GB", "zh-CN", "zh-TW"]);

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

/**
 * Strip web-only assets (OG images, pre-compressed .br/.gz siblings, extra
 * locales, and Java-classpath TTF fonts) so the Tauri bundle stays compact.
 */
function cansSlimDistPlugin(outDir: string): Plugin {
  return {
    name: "cans-slim-dist",
    apply: "build",
    async closeBundle() {
      const distDir = path.resolve(import.meta.dirname, outDir);
      await Promise.all([
        fs.rm(path.join(distDir, "og_images"), { recursive: true, force: true }),
        fs.rm(path.join(distDir, "og-metadata.json"), { force: true }),
        fs.rm(path.join(distDir, "og-metadata.saas.json"), { force: true }),
        fs.rm(path.join(distDir, "mockServiceWorker.js"), { force: true }),
        fs.rm(path.join(distDir, "fonts"), { recursive: true, force: true }),
      ]);

      const localesDir = path.join(distDir, "locales");
      const localeEntries = await fs.readdir(localesDir).catch(() => []);
      await Promise.all(
        localeEntries
          .filter((name) => !KEEP_LOCALES.has(name))
          .map((name) =>
            fs.rm(path.join(localesDir, name), { recursive: true, force: true }),
          ),
      );
    },
  };
}

function getPluginName(plugin: PluginOption): string {
  if (plugin && typeof plugin === "object" && "name" in plugin) {
    return String(plugin.name);
  }
  return "";
}

export default defineConfig(async (environment) => {
  const outDir = "dist-cans";
  const config = await upstream({ ...environment, mode: "core" });
  const filteredPlugins = (config.plugins ?? [])
    .flat(Infinity)
    .filter((plugin) => {
    const name = getPluginName(plugin).toLowerCase();
    return !(
      name.includes("compression") ||
      name.includes("static-copy") ||
      name === "prerender-og"
    );
  });
  return {
    ...config,
    plugins: [
      cansSaasStubPlugin(),
      ...filteredPlugins,
      viteStaticCopy({
        targets: [
          {
            src: "node_modules/pdfjs-dist/cmaps/*",
            dest: "pdfjs/cmaps",
          },
          {
            src: "node_modules/pdfjs-dist/standard_fonts/*",
            dest: "pdfjs/standard_fonts",
          },
          {
            src: "src/editor/core/assets/brand/modern-logo/*",
            dest: "modern-logo",
          },
        ],
      }),
      cansSlimDistPlugin(outDir),
    ],
    build: { ...config.build, outDir },
  };
});
