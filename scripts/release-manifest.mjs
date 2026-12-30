import { createHash } from "node:crypto";
import { readFile, readdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

const HASH_PATTERN = /^[a-f0-9]{64}$/;
const VERSION_PATTERN = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;
const COMMIT_PATTERN = /^(?:[a-f0-9]{40}|[a-f0-9]{64})$/;

function digest(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function normalizedPath(value) {
  if (
    typeof value !== "string" ||
    value.length === 0 ||
    value.includes("\\") ||
    path.posix.isAbsolute(value) ||
    value.split("/").some(part => part === "" || part === "." || part === "..")
  ) {
    throw new Error(`invalid bundle path: ${value}`);
  }
  return value;
}

async function listFiles(directory, relativeDirectory = "") {
  const files = [];
  for (const entry of await readdir(path.join(directory, relativeDirectory), {
    withFileTypes: true,
  })) {
    const relativePath = [relativeDirectory, entry.name].filter(Boolean).join("/");
    if (entry.isDirectory()) {
      files.push(...(await listFiles(directory, relativePath)));
    } else if (entry.isFile()) {
      files.push(relativePath);
    } else {
      throw new Error(`bundle contains a non-regular file: ${relativePath}`);
    }
  }
  return files.sort();
}

async function fileInventory(directory) {
  const files = await listFiles(directory);
  return Promise.all(
    files.map(async relativePath => ({
      path: relativePath,
      sha256: digest(await readFile(path.join(directory, ...relativePath.split("/")))),
    })),
  );
}

async function abiVersionFromWasm(artifactPath) {
  const bytes = await readFile(artifactPath);
  const module = new WebAssembly.Module(bytes);
  const instance = await WebAssembly.instantiate(module, {});
  const abiVersion = instance.exports.unikern_abi_version?.();
  if (!Number.isSafeInteger(abiVersion) || abiVersion < 1) {
    throw new Error("WASM artifact does not expose a valid unikern_abi_version");
  }
  return abiVersion;
}

function validateManifest(manifest) {
  if (manifest?.manifestVersion !== 1) {
    throw new Error("unsupported release manifest version");
  }
  if (typeof manifest.unikernVersion !== "string" || !VERSION_PATTERN.test(manifest.unikernVersion)) {
    throw new Error("invalid UniKern version");
  }
  if (!Number.isSafeInteger(manifest.abiVersion) || manifest.abiVersion < 1) {
    throw new Error("invalid ABI version");
  }
  if (typeof manifest.sourceCommit !== "string" || !COMMIT_PATTERN.test(manifest.sourceCommit)) {
    throw new Error("invalid source commit");
  }
  if (
    manifest.artifact?.name !== "unikern.wasm" ||
    typeof manifest.artifact.sha256 !== "string" ||
    !HASH_PATTERN.test(manifest.artifact.sha256)
  ) {
    throw new Error("invalid canonical artifact entry");
  }
  if (!Array.isArray(manifest.moduleManifests) || manifest.moduleManifests.length === 0) {
    throw new Error("module manifest hashes are required");
  }
  for (const entry of manifest.moduleManifests) {
    normalizedPath(entry?.path);
    if (!entry.path.startsWith("modules/") || !entry.path.endsWith(".manifest.json")) {
      throw new Error(`invalid module manifest path: ${entry.path}`);
    }
    if (typeof entry.sha256 !== "string" || !HASH_PATTERN.test(entry.sha256)) {
      throw new Error(`invalid module manifest hash: ${entry.path}`);
    }
  }
  const modulePaths = manifest.moduleManifests.map(entry => entry.path);
  if (new Set(modulePaths).size !== modulePaths.length) {
    throw new Error("duplicate module manifest path");
  }
  if (
    typeof manifest.bundle?.name !== "string" ||
    path.basename(manifest.bundle.name) !== manifest.bundle.name ||
    typeof manifest.bundle.sha256 !== "string" ||
    !HASH_PATTERN.test(manifest.bundle.sha256) ||
    !Array.isArray(manifest.bundle.contents)
  ) {
    throw new Error("invalid bundle entry");
  }
  for (const entry of manifest.bundle.contents) {
    normalizedPath(entry?.path);
    if (typeof entry.sha256 !== "string" || !HASH_PATTERN.test(entry.sha256)) {
      throw new Error(`invalid bundle content hash: ${entry.path}`);
    }
  }
  const contentPaths = manifest.bundle.contents.map(entry => entry.path);
  if (new Set(contentPaths).size !== contentPaths.length) {
    throw new Error("duplicate bundle content path");
  }
  if (
    typeof manifest.buildWorkflow?.ref !== "string" ||
    manifest.buildWorkflow.ref.length === 0 ||
    typeof manifest.buildWorkflow.runId !== "string" ||
    !/^\d+$/.test(manifest.buildWorkflow.runId)
  ) {
    throw new Error("invalid build workflow identity");
  }
}

export async function createReleaseManifest({
  artifactPath,
  bundleArchivePath,
  bundleDirectory,
  runId,
  sourceCommit,
  version,
  workflowRef,
}) {
  const unikernVersion = version.startsWith("v") ? version.slice(1) : version;
  const kernelCargoToml = await readFile(
    new URL("../kernel/Cargo.toml", import.meta.url),
    "utf8",
  );
  const packageVersion = kernelCargoToml.match(/^version = "([^"]+)"$/m)?.[1];
  if (unikernVersion !== packageVersion) {
    throw new Error(`release version ${unikernVersion} does not match kernel version ${packageVersion}`);
  }
  const manifest = {
    manifestVersion: 1,
    unikernVersion,
    abiVersion: await abiVersionFromWasm(artifactPath),
    sourceCommit,
    artifact: {
      name: "unikern.wasm",
      sha256: digest(await readFile(artifactPath)),
    },
    moduleManifests: (await fileInventory(path.join(bundleDirectory, "modules"))).map(entry => ({
      path: `modules/${entry.path}`,
      sha256: entry.sha256,
    })),
    bundle: {
      name: path.basename(bundleArchivePath),
      sha256: digest(await readFile(bundleArchivePath)),
      contents: await fileInventory(bundleDirectory),
    },
    buildWorkflow: {
      ref: workflowRef,
      runId: String(runId),
    },
  };
  validateManifest(manifest);
  return manifest;
}

export async function verifyReleaseManifest({
  artifactPath,
  bundleArchivePath,
  bundleDirectory,
  manifestPath,
}) {
  const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
  validateManifest(manifest);
  if (digest(await readFile(artifactPath)) !== manifest.artifact.sha256) {
    throw new Error("unikern.wasm does not match the release manifest");
  }
  if (path.basename(bundleArchivePath) !== manifest.bundle.name) {
    throw new Error("web bundle name does not match the release manifest");
  }
  if (digest(await readFile(bundleArchivePath)) !== manifest.bundle.sha256) {
    throw new Error("web bundle does not match the release manifest");
  }
  const expectedContents = manifest.bundle.contents;
  const actualContents = await fileInventory(bundleDirectory);
  if (JSON.stringify(actualContents) !== JSON.stringify(expectedContents)) {
    throw new Error("web bundle contents do not match the release manifest");
  }
  const bundledArtifact = expectedContents.find(entry => entry.path === "unikern.wasm");
  if (bundledArtifact?.sha256 !== manifest.artifact.sha256) {
    throw new Error("manifest does not bind the bundle to the canonical WASM artifact");
  }
  const bundledModules = expectedContents
    .filter(entry => entry.path.startsWith("modules/") && entry.path.endsWith(".manifest.json"))
    .map(({ path: entryPath, sha256 }) => ({ path: entryPath, sha256 }));
  if (JSON.stringify(bundledModules) !== JSON.stringify(manifest.moduleManifests)) {
    throw new Error("module manifest hashes do not match bundle contents");
  }
  return manifest;
}

async function main(args) {
  const [command, ...values] = args;
  if (command === "generate" && values.length === 8) {
    const [
      manifestPath,
      artifactPath,
      bundleDirectory,
      bundleArchivePath,
      version,
      sourceCommit,
      workflowRef,
      runId,
    ] = values;
    const manifest = await createReleaseManifest({
      artifactPath,
      bundleArchivePath,
      bundleDirectory,
      runId,
      sourceCommit,
      version,
      workflowRef,
    });
    await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
    await verifyReleaseManifest({
      artifactPath,
      bundleArchivePath,
      bundleDirectory,
      manifestPath,
    });
  } else if (command === "verify" && values.length === 4) {
    const [manifestPath, artifactPath, bundleDirectory, bundleArchivePath] = values;
    await verifyReleaseManifest({
      artifactPath,
      bundleArchivePath,
      bundleDirectory,
      manifestPath,
    });
    console.log("Release manifest content matches the supplied release files.");
  } else {
    throw new Error(
      "usage: release-manifest.mjs generate <manifest> <artifact> <bundle-dir> <bundle-archive> <version> <commit> <workflow-ref> <run-id> | verify <manifest> <artifact> <bundle-dir> <bundle-archive>",
    );
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main(process.argv.slice(2)).catch(error => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
