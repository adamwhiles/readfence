# Signing and notarizing the macOS app

Release builds sign `Readfence.app` and the DMG with a Developer ID
certificate and have Apple notarize them, so a DMG downloaded in a browser
opens without a Gatekeeper warning. The release workflow
(`.github/workflows/build-macos-app.yml`) does this when the secrets below
are set; without them it falls back to ad-hoc signing and logs a warning.

This needs an Apple Developer Program membership. Only the team's Account
Holder can create a Developer ID certificate.

## 1. Developer ID Application certificate

In Xcode: **Settings → Accounts**, select the team, **Manage Certificates…**,
then **+ → Developer ID Application**. (Or create one at
developer.apple.com under Certificates, from a signing request made in
Keychain Access.)

Export it: in Keychain Access, under **My Certificates**, right-click
**Developer ID Application: …**, choose **Export**, save it as a `.p12` and
set a password.

Check it is there:

```sh
security find-identity -v -p codesigning
```

## 2. Notary API key

In App Store Connect: **Users and Access → Integrations → App Store Connect
API → Team Keys**, generate a key with Developer access. Download the
`AuthKey_XXXXXXXXXX.p8` file (it can only be downloaded once) and note the
**Key ID** and the **Issuer ID** shown above the list.

## 3. GitHub secrets

| Secret | Value |
|---|---|
| `MACOS_CERTIFICATE_P12` | the `.p12`, base64-encoded |
| `MACOS_CERTIFICATE_PASSWORD` | the `.p12` password |
| `MACOS_NOTARY_KEY` | the contents of the `.p8` file |
| `MACOS_NOTARY_KEY_ID` | the Key ID |
| `MACOS_NOTARY_ISSUER_ID` | the Issuer ID |

With the GitHub CLI, from the repository:

```sh
base64 -i DeveloperID.p12 | gh secret set MACOS_CERTIFICATE_P12
gh secret set MACOS_CERTIFICATE_PASSWORD
gh secret set MACOS_NOTARY_KEY < AuthKey_XXXXXXXXXX.p8
gh secret set MACOS_NOTARY_KEY_ID
gh secret set MACOS_NOTARY_ISSUER_ID
```

If the certificate is set but any of the others is missing, the job fails
rather than publishing an app that is signed but not notarized.

## Building a signed app locally

Save the notary key in the keychain once:

```sh
xcrun notarytool store-credentials readfence \
  --key AuthKey_XXXXXXXXXX.p8 --key-id <Key ID> --issuer <Issuer ID>
```

Then:

```sh
MACOS_SIGN_IDENTITY="Developer ID Application: <name> (<team id>)" \
MACOS_NOTARY_PROFILE=readfence \
packaging/macos/build-app.sh
```

The script signs the app with the hardened runtime, notarizes and staples
it, builds the zip and DMG from the stapled app, then notarizes and staples
the DMG. Each notarization usually takes a few minutes. If Apple rejects a
submission the script prints Apple's log and stops.

To check a result:

```sh
spctl --assess --type execute --verbose target/macos/Readfence.app
spctl --assess --type open --context context:primary-signature --verbose target/macos/Readfence-*-macos.dmg
xcrun stapler validate target/macos/Readfence-*-macos.dmg
```
