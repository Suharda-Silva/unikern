import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";

export const ABI_4_WASM = Buffer.from([
  0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
  0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7f,
  0x03, 0x02, 0x01, 0x00,
  0x07, 0x17, 0x01, 0x13, 0x75, 0x6e, 0x69, 0x6b, 0x65, 0x72, 0x6e,
  0x5f, 0x61, 0x62, 0x69, 0x5f, 0x76, 0x65, 0x72, 0x73, 0x69, 0x6f,
  0x6e, 0x00, 0x00,
  0x0a, 0x06, 0x01, 0x04, 0x00, 0x41, 0x04, 0x0b,
]);

export async function createReleaseFixture() {
  const directory = await mkdtemp(path.join(os.tmpdir(), "unikern-release-manifest-"));
  const bundleDirectory = path.join(directory, "bundle");
  const moduleDirectory = path.join(bundleDirectory, "modules");
  const artifactPath = path.join(directory, "unikern.wasm");
  const bundleArchivePath = path.join(directory, "unikern-web-v0.4.0.zip");
  const manifestPath = path.join(directory, "unikern-release-manifest.json");

  await mkdir(moduleDirectory, { recursive: true });
  await writeFile(artifactPath, ABI_4_WASM);
  await writeFile(path.join(bundleDirectory, "unikern.wasm"), ABI_4_WASM);
  await writeFile(path.join(bundleDirectory, "index.html"), "<html></html>\n");
  await writeFile(
    path.join(moduleDirectory, "clock.manifest.json"),
    '{"name":"clock"}\n',
  );
  await writeFile(bundleArchivePath, "fixture bundle bytes\n");

  return {
    artifactPath,
    bundleArchivePath,
    bundleDirectory,
    cleanup: () => rm(directory, { recursive: true, force: true }),
    manifestPath,
  };
}
