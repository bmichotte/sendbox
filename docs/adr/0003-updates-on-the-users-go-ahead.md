# Sendbox checks for updates, and installs them on the user's go-ahead

Sendbox checks the latest GitHub Release for a newer version at launch and every 24 hours (an hour after a check that failed), with Tauri's updater plugin, and offers it in the tray menu; nothing is downloaded or installed until the user clicks. This reverses the "no auto-update" of the first release: Sendbox stays in the menu bar for weeks, its users rarely visit its release page, and a copy that never updates keeps bugs fixed long ago. The check is on by default and can be turned off in Settings. Installing stays the user's call because it restarts Sendbox, which stops Capture for a moment and must not happen in the middle of someone's test run. Updates are signed with a Tauri update key, separate from the Apple Developer ID, and each installed copy refuses an update whose signature doesn't verify against the public key built into it.

## Considered Options

- **Stay manual**: no request off the machine at all, but users stay on old versions and have to notice new releases themselves.
- **Download and install in the background**: what the plugin makes easiest, but restarting a capture tool under a running test suite loses the Emails sent meanwhile, and it takes the decision away from the user.
- **Only say a release is out, linking to it**: no key to keep, but every update is still a manual reinstall.

## Consequences

- Besides the remote content of an Email the user opens, the update check is the only request Sendbox makes off the machine on its own, followed by the download once the user agrees. The README says what it sends, where, how often, and how to turn it off. Development builds never check: installing would replace their build folder.
- Installed copies trust only the public key they were built with. Losing the private key or its password means every user reinstalls by hand, so the maintainer keeps a backup; `scripts/setup-update-signing.sh` creates the key and says so.
- `requireSignedVersion` is on from the first signed release: the signature covers the version, so a tampered `latest.json` can't pass an older signed update off as a newer one.
- Each release carries the updates (the macOS `.app.tar.gz`, the Windows `-setup.exe`), their signatures and `latest.json`. The Release workflow stops before building without the update key, and before publishing a `latest.json` that misses a platform.
- 0.1.0 has no updater: its users install 0.2.0 by hand, once.
