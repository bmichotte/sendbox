#!/usr/bin/env node
// Usage: node scripts/check-update-signing.mjs
//
// Fails, naming what's missing, unless the release build can sign Sendbox's
// updates: the TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD
// environment variables (from the repository secrets) are set, and the update
// public key is in crates/sendbox-app/tauri.conf.json. Without them, `tauri
// build` would fail only once everything is built. Run from the repository
// root. scripts/setup-update-signing.sh sets all three.

import { readFileSync } from "node:fs";

const config = "crates/sendbox-app/tauri.conf.json";

const missingSecrets = ["TAURI_SIGNING_PRIVATE_KEY", "TAURI_SIGNING_PRIVATE_KEY_PASSWORD"].filter(
  (name) => !process.env[name],
);
const pubkey = JSON.parse(readFileSync(config, "utf8")).plugins?.updater?.pubkey;

const problems = [];
if (missingSecrets.length > 0) {
  problems.push(`these repository secrets are not set: ${missingSecrets.join(", ")}`);
}
if (!pubkey) {
  problems.push(`plugins.updater.pubkey in ${config} is empty`);
}

if (problems.length > 0) {
  console.log(
    `::error title=Update signing not set up::The build signs Sendbox's updates, but ${problems.join(
      "; and ",
    )}. Run scripts/setup-update-signing.sh and commit the public key; see docs/releasing.md.`,
  );
  process.exit(1);
}
