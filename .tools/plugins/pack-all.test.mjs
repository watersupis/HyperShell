import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { packAllExternalPlugins } from "./pack-all.mjs";
import { getPackageOutputPath, repoRoot } from "./pack.mjs";

async function withTempPluginsFixture(run) {
  const tempRoot = await mkdtemp(path.join(repoRoot, ".tools", "plugins", ".tmp-pack-test-"));
  const externalRoot = path.join(tempRoot, "external");
  const outputDir = path.join(tempRoot, ".packages");
  await mkdir(path.join(externalRoot, "alpha"), { recursive: true });
  await mkdir(path.join(externalRoot, "beta"), { recursive: true });
  await mkdir(outputDir, { recursive: true });

  await writeFile(
    path.join(externalRoot, "alpha", "plugin.json"),
    JSON.stringify({ id: "com.hypershell.alpha", version: "1.0.0" }),
  );
  await writeFile(
    path.join(externalRoot, "beta", "plugin.json"),
    JSON.stringify({ id: "com.hypershell.beta", version: "2.0.0" }),
  );

  try {
    await run({ externalRoot, outputDir });
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
}

test("skips all plugins and plugin-api build when matching versions already exist", async () => {
  await withTempPluginsFixture(async ({ externalRoot, outputDir }) => {
    await writeFile(getPackageOutputPath("com.hypershell.alpha", "1.0.0", outputDir), "zip");
    await writeFile(getPackageOutputPath("com.hypershell.beta", "2.0.0", outputDir), "zip");

    let apiBuilds = 0;
    const packedDirs = [];

    const result = await packAllExternalPlugins({
      externalPluginsRoot: externalRoot,
      outputDirectory: outputDir,
      buildApi: () => { apiBuilds += 1; },
      packOne: async (dir) => {
        packedDirs.push(dir);
        return { skipped: false, id: "x", version: "0", outputPath: path.join(outputDir, "x-0.hspkg") };
      },
      log: () => {},
    });

    assert.equal(apiBuilds, 0);
    assert.deepEqual(packedDirs, []);
    assert.equal(result.packaged.length, 0);
    assert.equal(result.skipped.length, 2);
  });
});

test("repackages only plugins whose version changed and builds plugin-api once", async () => {
  await withTempPluginsFixture(async ({ externalRoot, outputDir }) => {
    await writeFile(getPackageOutputPath("com.hypershell.alpha", "1.0.0", outputDir), "zip");
    // beta has an older version packaged, so 2.0.0 must be built
    await writeFile(getPackageOutputPath("com.hypershell.beta", "1.9.0", outputDir), "old");

    let apiBuilds = 0;
    const packedDirs = [];

    const result = await packAllExternalPlugins({
      externalPluginsRoot: externalRoot,
      outputDirectory: outputDir,
      buildApi: () => { apiBuilds += 1; },
      packOne: async (dir, opts) => {
        packedDirs.push({ name: path.basename(dir), skipApiBuild: opts.skipApiBuild });
        return {
          skipped: false,
          id: "com.hypershell.beta",
          version: "2.0.0",
          outputPath: getPackageOutputPath("com.hypershell.beta", "2.0.0", outputDir),
        };
      },
      log: () => {},
    });

    assert.equal(apiBuilds, 1);
    assert.deepEqual(packedDirs, [{ name: "beta", skipApiBuild: true }]);
    assert.equal(result.packaged.length, 1);
    assert.equal(result.skipped.length, 1);
    assert.equal(result.skipped[0].id, "com.hypershell.alpha");
  });
});

test("force mode repackages all plugins even when version matches", async () => {
  await withTempPluginsFixture(async ({ externalRoot, outputDir }) => {
    await writeFile(getPackageOutputPath("com.hypershell.alpha", "1.0.0", outputDir), "zip");
    await writeFile(getPackageOutputPath("com.hypershell.beta", "2.0.0", outputDir), "zip");

    let apiBuilds = 0;
    const packedNames = [];

    const result = await packAllExternalPlugins({
      externalPluginsRoot: externalRoot,
      outputDirectory: outputDir,
      force: true,
      buildApi: () => { apiBuilds += 1; },
      packOne: async (dir) => {
        const name = path.basename(dir);
        packedNames.push(name);
        return { skipped: false, id: name, version: "1", outputPath: path.join(outputDir, `${name}-1.hspkg`) };
      },
      log: () => {},
    });

    assert.equal(apiBuilds, 1);
    assert.deepEqual(packedNames, ["alpha", "beta"]);
    assert.equal(result.packaged.length, 2);
    assert.equal(result.skipped.length, 0);
  });
});
