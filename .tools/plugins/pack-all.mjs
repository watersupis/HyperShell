import { existsSync } from "node:fs";
import { readdir } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  buildPluginApi,
  defaultPackagesDirectory,
  getPackageOutputPath,
  packPlugin,
  readRawPluginManifest,
  repoRoot,
} from "./pack.mjs";

export async function discoverExternalPluginDirs(
  externalPluginsRoot = path.join(repoRoot, "plugins", "external"),
) {
  let entries;
  try {
    entries = await readdir(externalPluginsRoot, { withFileTypes: true });
  } catch (error) {
    if (error.code === "ENOENT") return [];
    throw error;
  }
  const dirs = [];
  for (const entry of entries) {
    if (!entry.isDirectory()) continue;
    const candidateDir = path.join(externalPluginsRoot, entry.name);
    if (existsSync(path.join(candidateDir, "plugin.json"))) {
      dirs.push(candidateDir);
    }
  }
  dirs.sort((a, b) => a.localeCompare(b));
  return dirs;
}

export async function packAllExternalPlugins(options = {}) {
  const {
    externalPluginsRoot = path.join(repoRoot, "plugins", "external"),
    outputDirectory = defaultPackagesDirectory,
    force = false,
    buildApi = buildPluginApi,
    packOne = packPlugin,
    log = (line) => process.stdout.write(`${line}\n`),
  } = options;

  const pluginDirs = await discoverExternalPluginDirs(externalPluginsRoot);
  if (pluginDirs.length === 0) {
    throw new Error(`No external plugin manifests found in ${externalPluginsRoot}`);
  }

  const pending = [];
  const skipped = [];

  for (const pluginDir of pluginDirs) {
    const { rawManifest } = await readRawPluginManifest(pluginDir);
    const id = rawManifest?.id;
    const version = rawManifest?.version;
    if (
      !force &&
      typeof id === "string" &&
      typeof version === "string" &&
      existsSync(getPackageOutputPath(id, version, outputDirectory))
    ) {
      const outputPath = getPackageOutputPath(id, version, outputDirectory);
      skipped.push({ id, version, outputPath });
      log(`[skip] ${id}@${version} (version unchanged): ${path.relative(repoRoot, outputPath)}`);
      continue;
    }
    pending.push({ pluginDir, id, version });
  }

  const packaged = [];
  if (pending.length > 0) {
    buildApi(repoRoot);
    for (const item of pending) {
      log(`[pack] ${item.id ?? path.basename(item.pluginDir)}@${item.version ?? "unknown"}`);
      const result = await packOne(item.pluginDir, {
        outputDirectory,
        skipApiBuild: true,
        force: true,
      });
      packaged.push(result);
      log(`[done] ${path.relative(repoRoot, result.outputPath)}`);
    }
  }

  log(
    `Summary: packaged ${packaged.length}, skipped ${skipped.length} (unchanged version), output: ${path.relative(repoRoot, outputDirectory)}`,
  );

  return { packaged, skipped, outputDirectory };
}

const isDirectRun =
  process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);

if (isDirectRun) {
  const args = new Set(process.argv.slice(2).filter((argument) => argument !== "--"));
  const force = args.has("--force") || args.has("-f");
  await packAllExternalPlugins({ force });
}
