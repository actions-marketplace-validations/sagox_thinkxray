#!/usr/bin/env node
"use strict";

const crypto = require("crypto");
const fs = require("fs");
const https = require("https");
const os = require("os");
const path = require("path");
const { execFileSync, spawnSync } = require("child_process");

const VERSION = "v0.4.0";
const REPO = "sagox/thinkxray";

function resolveTarget() {
  const key = `${process.platform}-${process.arch}`;
  switch (key) {
    case "linux-x64":
      return { target: "x86_64-unknown-linux-gnu", ext: "tar.gz", bin: "thinkxray" };
    case "linux-arm64":
      return { target: "aarch64-unknown-linux-gnu", ext: "tar.gz", bin: "thinkxray" };
    case "darwin-x64":
      return { target: "x86_64-apple-darwin", ext: "tar.gz", bin: "thinkxray" };
    case "darwin-arm64":
      return { target: "aarch64-apple-darwin", ext: "tar.gz", bin: "thinkxray" };
    case "win32-x64":
      return { target: "x86_64-pc-windows-msvc", ext: "zip", bin: "thinkxray.exe" };
    default:
      throw new Error(`Unsupported platform ${key}; install via cargo install --git https://github.com/${REPO}`);
  }
}

function downloadBuffer(url, redirects = 0) {
  if (redirects > 5) {
    return Promise.reject(new Error(`Too many redirects downloading ${url}`));
  }
  return new Promise((resolve, reject) => {
    https.get(url, { headers: { "User-Agent": "thinkxray-npx" } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        res.resume();
        return resolve(downloadBuffer(res.headers.location, redirects + 1));
      }
      if (res.statusCode !== 200) {
        res.resume();
        return reject(new Error(`HTTP ${res.statusCode} fetching ${url}`));
      }
      const chunks = [];
      res.on("data", (c) => chunks.push(c));
      res.on("end", () => resolve(Buffer.concat(chunks)));
    }).on("error", reject);
  });
}

function findOnPath(binName) {
  const pathEnv = process.env.PATH || "";
  for (const dir of pathEnv.split(path.delimiter)) {
    if (!dir) continue;
    const candidate = path.join(dir, binName);
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }
  return null;
}

async function ensureBinary() {
  const spec = resolveTarget();
  if (process.env.THINKXRAY_BIN && fs.existsSync(process.env.THINKXRAY_BIN)) {
    return process.env.THINKXRAY_BIN;
  }

  const cacheDir = path.join(os.homedir(), ".cache", "thinkxray", VERSION);
  const cachedBin = path.join(cacheDir, spec.bin);
  if (fs.existsSync(cachedBin)) {
    return cachedBin;
  }

  const onPath = findOnPath(spec.bin);
  if (onPath) {
    return onPath;
  }

  const archiveName = `thinkxray-${spec.target}.${spec.ext}`;
  const baseUrl = `https://github.com/${REPO}/releases/download/${VERSION}`;
  process.stderr.write(`thinkxray ${VERSION}: downloading ${archiveName} (SHA-256 verified)...\n`);

  const [archiveBuf, sumsBuf] = await Promise.all([
    downloadBuffer(`${baseUrl}/${archiveName}`),
    downloadBuffer(`${baseUrl}/sha256sums.txt`),
  ]);

  const expectedLine = sumsBuf
    .toString("utf8")
    .split(/\r?\n/)
    .find((line) => line.trim().endsWith(` ${archiveName}`));
  if (!expectedLine) {
    throw new Error(`Checksum entry for ${archiveName} missing in sha256sums.txt`);
  }
  const expectedHash = expectedLine.trim().split(/\s+/)[0].toLowerCase();
  const actualHash = crypto.createHash("sha256").update(archiveBuf).digest("hex").toLowerCase();
  if (expectedHash !== actualHash) {
    throw new Error(`SHA-256 mismatch for ${archiveName}: expected ${expectedHash}, got ${actualHash}`);
  }

  fs.mkdirSync(cacheDir, { recursive: true });
  const tmpArchive = path.join(cacheDir, archiveName);
  fs.writeFileSync(tmpArchive, archiveBuf);
  try {
    if (spec.ext === "tar.gz") {
      execFileSync("tar", ["-xzf", tmpArchive, "-C", cacheDir], { stdio: "inherit" });
    } else {
      execFileSync(
        "powershell",
        ["-NoProfile", "-Command", `Expand-Archive -Force '${tmpArchive}' '${cacheDir}'`],
        { stdio: "inherit" }
      );
    }
    if (process.platform !== "win32") {
      fs.chmodSync(cachedBin, 0o755);
    }
  } finally {
    fs.rmSync(tmpArchive, { force: true });
  }
  return cachedBin;
}

(async () => {
  try {
    const bin = await ensureBinary();
    const args = process.argv.slice(2);
    const res = spawnSync(bin, args, { stdio: "inherit" });
    if (res.error) {
      throw res.error;
    }
    process.exit(res.status === null ? 1 : res.status);
  } catch (err) {
    process.stderr.write(`error: ${err.message || err}\n`);
    process.exit(1);
  }
})();
