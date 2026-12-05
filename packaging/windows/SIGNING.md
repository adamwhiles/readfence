# Signing the Windows build

Release builds sign `readfence.exe` and the MSI with Authenticode through
Azure Artifact Signing (formerly Trusted Signing), the same setup as
please-fix-unity. Unsigned downloads get a SmartScreen warning, and Smart App
Control blocks them outright. Artifact Signing issues short-lived
certificates from a Microsoft-managed root, so there is no `.pfx` to store.

The release workflow (`.github/workflows/release.yml`, the Windows leg of
`build-local-artifacts`) signs when the settings below are set. Without them
the Windows build still ships, unsigned, and the verify step logs a warning.

## Settings

The same signing account, certificate profile and app registration as the
other projects. GitHub secrets can't be read back or copied between
repositories, so enter the values again here: **Settings → Secrets and
variables → Actions**.

| Secret | Value |
|---|---|
| `AZURE_TENANT_ID` | the tenant (directory) ID |
| `AZURE_CLIENT_ID` | the app registration's client ID |
| `AZURE_CLIENT_SECRET` | a client secret of that app registration |

| Variable | Value |
|---|---|
| `AZURE_SIGNING_ENDPOINT` | the signing account's endpoint, e.g. `https://eus.codesigning.azure.net/` |
| `AZURE_SIGNING_ACCOUNT` | the signing account name |
| `AZURE_SIGNING_PROFILE` | the certificate profile name |

With the GitHub CLI, from the repository:

```sh
gh secret set AZURE_TENANT_ID
gh secret set AZURE_CLIENT_ID
gh secret set AZURE_CLIENT_SECRET
gh variable set AZURE_SIGNING_ENDPOINT --body https://eus.codesigning.azure.net/
gh variable set AZURE_SIGNING_ACCOUNT --body <account name>
gh variable set AZURE_SIGNING_PROFILE --body <profile name>
```

## What the workflow does

1. `dist build` compiles `readfence.exe` and packs the zip and the MSI.
2. The exe is signed, and `dist build` runs again so the zip and the MSI
   carry the signed copy. cargo has nothing to rebuild the second time.
3. The MSI is signed, and its `.sha256` file and its checksum in the dist
   manifest are written again, since signing changes its bytes.
4. The verify step extracts the exe from the zip and from the MSI and checks
   that both, and the MSI itself, are validly signed and timestamped. If
   signing is configured and any of them isn't, the release fails.

That is two signatures a release. The timestamp matters: the certificates
last three days, and without one the signature would expire with them.

## Checking a download

In PowerShell:

```powershell
Get-AuthenticodeSignature .\readfence-x86_64-pc-windows-msvc.msi | Format-List Status, SignerCertificate, TimeStamperCertificate
```

Or open the file's **Properties → Digital Signatures** tab.

## Linux and every other download

Linux has no OS-level code signing. Instead, the release job attaches a
signed build-provenance attestation to every download (Linux tarballs, the
Windows zip and MSI, the macOS DMG, the installer script and the source
archive), recording that it was built by this repository's release workflow.
It needs no keys or settings. Check a file with:

```sh
gh attestation verify readfence-x86_64-unknown-linux-gnu.tar.xz -R adamwhiles/readfence
```

macOS signing and notarization are in `packaging/macos/SIGNING.md`.
