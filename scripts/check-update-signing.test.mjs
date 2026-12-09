// Both release builds run `node scripts/check-update-signing.mjs` from the
// repository root before building anything. These tests run it the same way,
// in a throwaway folder holding a tauri.conf.json shaped like ours.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";

const script = join(import.meta.dirname, "check-update-signing.mjs");
const roots = [];

after(() => {
  for (const dir of roots) rmSync(dir, { recursive: true, force: true });
});

/// A repository whose tauri.conf.json holds `pubkey` as the update public key.
function repositoryWithPubkey(pubkey) {
  const root = mkdtempSync(join(tmpdir(), "sendbox-update-signing-"));
  roots.push(root);
  const app = join(root, "crates", "sendbox-app");
  mkdirSync(app, { recursive: true });
  writeFileSync(
    join(app, "tauri.conf.json"),
    JSON.stringify({ plugins: { updater: { pubkey, endpoints: [] } } }),
  );
  return root;
}

const secrets = {
  TAURI_SIGNING_PRIVATE_KEY: "a private key",
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "its password",
};

function checkUpdateSigning(root, env) {
  // GitHub Actions passes an unset secret as an empty variable.
  const environment = {
    ...process.env,
    TAURI_SIGNING_PRIVATE_KEY: "",
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "",
    ...env,
  };
  return spawnSync(process.execPath, [script], { cwd: root, encoding: "utf8", env: environment });
}

test("accepts both secrets and a public key in tauri.conf.json", () => {
  const root = repositoryWithPubkey("dW50cnVzdGVkIGNvbW1lbnQ=");

  const run = checkUpdateSigning(root, secrets);

  assert.equal(run.status, 0, run.stdout);
});

test("names the secrets that are not set", () => {
  const root = repositoryWithPubkey("dW50cnVzdGVkIGNvbW1lbnQ=");

  const run = checkUpdateSigning(root, {
    TAURI_SIGNING_PRIVATE_KEY: "a private key",
  });

  assert.notEqual(run.status, 0);
  assert.match(run.stdout, /::error /);
  assert.match(run.stdout, /TAURI_SIGNING_PRIVATE_KEY_PASSWORD/);
  assert.doesNotMatch(run.stdout, /TAURI_SIGNING_PRIVATE_KEY[,.]/);
});

test("says the public key is missing from tauri.conf.json", () => {
  const root = repositoryWithPubkey("");

  const run = checkUpdateSigning(root, secrets);

  assert.notEqual(run.status, 0);
  assert.match(run.stdout, /plugins\.updater\.pubkey/);
  assert.match(run.stdout, /setup-update-signing\.sh/);
});
