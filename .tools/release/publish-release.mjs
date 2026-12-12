import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import path from "node:path";

const releaseDir = path.resolve(process.cwd(), process.env.RELEASE_DIR ?? "apps/desktop/release");
const tag = process.env.RELEASE_TAG ?? process.argv[2];
if (!tag) {
  console.error("Usage: RELEASE_TAG=v0.3.2 pnpm release:publish");
  process.exit(1);
}
if (!process.env.GH_TOKEN && !process.env.GITHUB_TOKEN) {
  console.error("GH_TOKEN or GITHUB_TOKEN is required.");
  process.exit(1);
}
if (!existsSync(releaseDir)) {
  console.error(`Release directory does not exist: ${releaseDir}`);
  process.exit(1);
}

const files = readdirSync(releaseDir, { withFileTypes: true })
  .filter((entry) => entry.isFile())
  .map((entry) => path.join(releaseDir, entry.name))
  .sort((left, right) => left.localeCompare(right));
if (files.length === 0) {
  console.error(`No release artifacts found in ${releaseDir}`);
  process.exit(1);
}

const ghEnv = { ...process.env, GH_TOKEN: process.env.GH_TOKEN ?? process.env.GITHUB_TOKEN };
execFileSync(process.execPath, [path.resolve(".tools/release/verify-tag-version.mjs"), "--ref-name", tag], { stdio: "inherit" });

const manifestPath = path.join(releaseDir, "release-manifest.json");
if (existsSync(manifestPath)) {
  const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  if (manifest.version !== tag.slice(1)) {
    console.error(`Release manifest version ${manifest.version} does not match tag ${tag}.`);
    process.exit(1);
  }
}

try {
  execFileSync("gh", ["release", "view", tag], { stdio: "ignore", env: ghEnv });
} catch {
  execFileSync("gh", ["release", "create", tag, "--verify-tag", "--generate-notes", "--title", tag], { stdio: "inherit", env: ghEnv });
}

const updateMetadata = files.filter((file) => /^latest.*\.yml$/i.test(path.basename(file)));
const otherFiles = files.filter((file) => !updateMetadata.includes(file));
execFileSync("gh", ["release", "upload", tag, ...otherFiles, "--clobber"], { stdio: "inherit", env: ghEnv });
if (updateMetadata.length > 0) {
  execFileSync("gh", ["release", "upload", tag, ...updateMetadata, "--clobber"], { stdio: "inherit", env: ghEnv });
}
console.log(`Published ${files.length} artifacts to ${tag}`);
