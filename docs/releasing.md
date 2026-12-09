# Cutting a release

Releases are built by GitHub Actions (`.github/workflows/release.yml`) when a version tag is pushed. The Sendbox version lives in one place: `version` under `[workspace.package]` in the root `Cargo.toml`, and the tag must be `v` followed by it.

Before the first release with updates (0.2.0), set up the update key once: see [Update signing](#update-signing).

1. On an up-to-date `main` with green CI, set the new version in `Cargo.toml`:

   ```toml
   [workspace.package]
   version = "0.2.0"
   ```

2. Refresh `Cargo.lock` (CI builds with `--locked`) and commit:

   ```sh
   cargo check --workspace
   git commit -am "chore(release): v0.2.0"
   ```

3. Tag that commit and push both:

   ```sh
   git tag v0.2.0
   git push origin main v0.2.0
   ```

The Release workflow then:

1. checks that the tag matches the version in `Cargo.toml`, and stops before building anything if it doesn't;
2. creates a draft GitHub Release for the tag, with generated release notes;
3. builds the macOS universal `.dmg` (signed with the Developer ID, notarized and stapled) and the Windows x64 `-setup.exe` and attaches them to the draft, with the updates signed with the update key: `Sendbox_<version>_universal.app.tar.gz` (the notarized app) and the `-setup.exe` itself, their `.sig` files, and `latest.json`;
4. checks that `latest.json` announces the tag's version for `darwin-aarch64`, `darwin-x86_64` and `windows-x86_64`, then publishes the release.

Installed copies of Sendbox (0.2.0 and later) read `latest.json` from the latest published release, so they see the new version as soon as it's published, not while it's a draft.

If a build fails for a transient reason, use **Re-run failed jobs** on the workflow run; it uploads to the same draft. Each build adds its platforms to the draft's `latest.json`; if both wrote it at the same moment, one platform may be missing, and **Publish release** stops, naming it. Re-run that platform's build job (**Build (macOS universal)** for `darwin-…`, **Build (Windows x64)** for `windows-…`): it adds its platforms again, and **Publish release** runs after it. If the release needs a code change, delete the draft release on GitHub and the tag (`git push --delete origin v0.2.0 && git tag -d v0.2.0`), fix, and tag again. A tag that doesn't match the version only needs deleting and re-tagging: nothing was created.

## macOS signing secrets

The macOS build signs Sendbox with a Developer ID Application certificate and notarizes it with an App Store Connect API key. It stops before building, naming what's missing, unless these repository secrets are set (**Settings → Secrets and variables → Actions**):

| Secret | Holds |
| --- | --- |
| `APPLE_CERTIFICATE` | The Developer ID Application certificate and its private key, exported as a `.p12`, base64-encoded. |
| `APPLE_CERTIFICATE_PASSWORD` | The password the `.p12` was exported with. |
| `APPLE_SIGNING_IDENTITY` | The certificate's name, e.g. `Developer ID Application: Jane Doe (TEAMID)`. The build fails if it doesn't match the certificate. |
| `APPLE_API_ISSUER` | The App Store Connect issuer ID (**Users and Access → Integrations → App Store Connect API**). |
| `APPLE_API_KEY` | The ID of the App Store Connect API key. |
| `APPLE_API_PRIVATE_KEY` | The full contents of that key's `AuthKey_<key id>.p8` file. |

The workflow writes the `.p8` to a temporary file for the build and deletes it afterwards. `KEYCHAIN_PASSWORD` is not used: Tauri imports the certificate into a throwaway keychain with a random password of its own.

To create or renew them (the certificate expires after five years), the Apple Developer Account Holder runs this from the repository, on a Mac with `gh` logged in:

```sh
./scripts/setup-macos-signing.sh
```

It walks through creating the Developer ID Application certificate and the App Store Connect API key in the browser, packages and checks the certificate, and sets the six secrets with `gh secret set`. Secret values are never printed; working files stay in `~/.sendbox-signing/`.

## Update signing

Sendbox installs an update only if it is signed with the update key: a Tauri (minisign) key pair, separate from the Apple Developer ID. The public key is in `crates/sendbox-app/tauri.conf.json` (`plugins.updater.pubkey`), and every build embeds it. Both release builds stop before building, naming what's missing, unless the public key is there and these repository secrets are set:

| Secret | Holds |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | The private update key: the contents of the key file `tauri signer generate` writes. |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The password that protects it. |

To create them, run this from the repository, with `gh` logged in and `npm ci` done:

```sh
./scripts/setup-update-signing.sh
```

It generates the key pair with `tauri signer generate` (tauri asks for the password), keeps the private key in `~/.sendbox-update-signing/`, outside the repository, and asks you to back up the key file and its password, then writes the public key into `tauri.conf.json` and sets the two secrets with `gh secret set`. The private key and its password are never printed. Commit and push `tauri.conf.json` before tagging.

**Never lose the private key or its password.** Installed copies trust only the public key they were built with: with a new key, every user has to download and reinstall Sendbox by hand. To set the secrets again (a new repository, say), run the wizard and keep the existing key: copy it back to `~/.sendbox-update-signing/sendbox-update.key` from your backup first.

Without the update key, a local `npm run tauri build` stops after bundling, once it reaches the update signing: build with `npm run tauri build -- --no-sign` instead, which skips it (and macOS code signing).

## Check an update by hand

On a Mac or a Windows PC, install an older release (0.2.0 or later), then publish a newer one. Within 24 hours, or at once with **Check for updates…** or by relaunching Sendbox, the tray menu shows **Update to X.Y.Z…**. Choose it, then **Update**: Sendbox restarts on the new version (the version shows in the Check for updates… dialog). An update whose signature doesn't verify is refused with an error, and the running Sendbox stays as it was.

## Dry run: a signed `.dmg` without a release

To check signing and notarization before tagging, run the Release workflow by hand on a pushed branch:

```sh
gh workflow run release.yml --ref <branch>
gh run watch   # pick the run that just started
```

A manual run builds only the macOS `.dmg`, signs, notarizes and staples it, and keeps it as a workflow artifact, with the signed update in `update-macos-universal` (`Sendbox_<version>_universal.app.tar.gz` and its `.sig`). It needs the update signing secrets too, and the public key in `tauri.conf.json` on that branch. It doesn't check the tag or create a release. Download the artifacts from the **Artifacts** section at the bottom of the run's summary page (`gh run view <run-id> --web`). Downloading the `.dmg` with a browser marks it as quarantined, like a colleague's download, so Gatekeeper checks it when it's opened.

The update must be the notarized app:

```sh
unzip update-macos-universal.zip
tar xzf Sendbox_0.2.0_universal.app.tar.gz         # Sendbox.app
xcrun stapler validate Sendbox.app                 # "The validate action worked!"
spctl -a -vvv Sendbox.app                          # "accepted", "source=Notarized Developer ID"
```

## Verify a downloaded `.dmg`

On a Mac, for a `.dmg` from a release or a dry run:

```sh
spctl -a -vvv -t install Sendbox_0.2.0_universal.dmg   # "accepted", "source=Notarized Developer ID"
xcrun stapler validate Sendbox_0.2.0_universal.dmg     # "The validate action worked!"
```

Then open it, drag Sendbox into Applications and launch it: no Gatekeeper dialog should appear.
