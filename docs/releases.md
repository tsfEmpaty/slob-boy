# Publishing and checking installers

## Release notes

The [release workflow](../.github/workflows/release.yml) runs for a version
tag. Keep the tag and the version in Cargo.toml in sync. Add a matching
`## [1.2.3]` section to [CHANGELOG.md](../CHANGELOG.md). The workflow uses
that section as the release body. To write a custom introduction instead,
add `.github/releases/v1.2.3.md` before tagging. See the
[v1.2.1 example](../.github/releases/v1.2.1.md).

The release job checks all five package names, writes `SHA256SUMS` and
requests a GitHub build attestation for the final files. For releases
produced by this workflow, verify the downloaded file with GitHub CLI.

```sh
gh attestation verify "SlobBoy-vX.Y.Z-Windows-Setup.exe" --repo tsfEmpaty/slob-boy
```

An [attestation](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations)
identifies the repository and workflow that produced a file. Windows
and macOS use separate publisher signatures. Attestations and signing
changes apply to future builds only.

## itch.io

After every release, `itch.yml` replaces the installers on
[itch.io](https://empaty.itch.io/slob-boy) with the new ones. It needs the secret
`BUTLER_API_KEY`, an itch.io API key. To send a release again, run:

```sh
gh workflow run itch.yml -f tag=v1.4.0
```

## Publisher signing

Both providers are optional. Configure them in **Settings → Secrets and
variables → Actions**. Keep private keys, passwords and credentials out
of the repository and chat. Enable each switch only when its credentials
are ready. An enabled provider must complete successfully to publish.
Keep permission to push release tags restricted to trusted maintainers.

### Windows

The workflow signs the final NSIS setup executable. It checks Authenticode
and the timestamp before making checksums. Configure a public trust profile
in [Microsoft Artifact Signing](https://github.com/Azure/artifact-signing-action)
and a federated identity for this repository's release tags. Scope the
Certificate Profile Signer role to the intended profile.

- Set secrets `AZURE_CLIENT_ID`, `AZURE_TENANT_ID` and `AZURE_SUBSCRIPTION_ID`.
- Set variables `SIGNING_ENDPOINT`, `SIGNING_ACCOUNT` and `SIGNING_PROFILE`.
- Set the variable `WINDOWS_SIGNING` to `true` for tag releases.

The executable inside the installer does not receive a separate signature
from this step.

### macOS

Use a [Developer ID Application](https://developer.apple.com/developer-id/)
certificate with its private key. The packaging script signs the app with
the hardened runtime, signs the disk image, submits it for
[notarization](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow)
and staples the accepted ticket to the disk image.

- Set `DEVELOPER_ID_P12` to the Base64-encoded, password-protected P12.
  Store its password as `P12_PASSWORD`. Both are secrets.
- Set secrets `APPLE_ID`, `APPLE_TEAM_ID` and `NOTARY_PASSWORD`. The last
  value is an app-specific password for the Apple account.
- Set the variable `MACOS_SIGNING` to `true` for tag releases.

Manual branch builds and releases with signing disabled keep the existing
ad hoc app signature.

## Check a published build

Run **Actions → Check published installers → Run workflow** with the
published tag. Each job uses a fresh hosted runner. The workflow verifies
the release digest, installs or opens the matching package, launches Slob
Boy with a sample image and uploads a screenshot. Review the screenshots
for the canvas, artwork and controls. Each should show the planet without
an error dialog. The AppImage test uses extraction rather than a FUSE mount.

Before promotion, also download through a browser on clean desktop systems.
Check the publisher prompt, launch from the normal application menu, open
an image, export a PNG, reopen it and uninstall. Check both Intel and Apple
silicon Macs. Hosted screenshots do not test browser quarantine, SmartScreen
reputation, hardware acceleration on every GPU or every first-run prompt.
