import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { promisify } from "node:util";
import test from "node:test";
import { verifyReleaseManifest } from "../scripts/release-manifest.mjs";
import { createReleaseFixture } from "./fixtures/release-manifest.mjs";

const execFileAsync = promisify(execFile);

async function createManifest(fixture) {
  await execFileAsync(process.execPath, [
    new URL("../scripts/release-manifest.mjs", import.meta.url).pathname,
    "generate",
    fixture.manifestPath,
    fixture.artifactPath,
    fixture.bundleDirectory,
    fixture.bundleArchivePath,
    "v0.4.0",
    "a".repeat(40),
    "Suharda-Silva/unikern/.github/workflows/release.yml@refs/tags/v0.4.0",
    "123456789",
  ]);
}

test("valid release manifest binds metadata to the exact WASM and bundle bytes", async t => {
  const fixture = await createReleaseFixture();
  t.after(fixture.cleanup);
  await createManifest(fixture);

  const manifest = await verifyReleaseManifest(fixture);
  assert.equal(manifest.manifestVersion, 1);
  assert.equal(manifest.unikernVersion, "0.4.0");
  assert.equal(manifest.abiVersion, 4);
  assert.equal(manifest.artifact.name, "unikern.wasm");
  assert.equal(
    manifest.artifact.sha256,
    manifest.bundle.contents.find(entry => entry.path === "unikern.wasm").sha256,
  );
  assert.deepEqual(manifest.moduleManifests, [
    {
      path: "modules/clock.manifest.json",
      sha256: manifest.bundle.contents.find(entry => entry.path === "modules/clock.manifest.json")
        .sha256,
    },
  ]);
});

test("tampered release manifest is rejected", async t => {
  const fixture = await createReleaseFixture();
  t.after(fixture.cleanup);
  await createManifest(fixture);

  const manifest = JSON.parse(await readFile(fixture.manifestPath, "utf8"));
  manifest.artifact.sha256 = "0".repeat(64);
  await writeFile(fixture.manifestPath, JSON.stringify(manifest));

  await assert.rejects(verifyReleaseManifest(fixture), /unikern\.wasm does not match/);
});

test("missing release manifest is rejected", async t => {
  const fixture = await createReleaseFixture();
  t.after(fixture.cleanup);

  await assert.rejects(verifyReleaseManifest(fixture), { code: "ENOENT" });
});
