# Releases

A tag `v<x.y.z>` starts [`release.yml`](../.github/workflows/release.yml). It builds the packages, signs those it has a key for, and puts them with `SHA256SUMS` on a **draft** release. Nothing is public until a maintainer publishes the draft.

## Cut a release

1. In a pull request, raise the version with `npm version <x.y.z> --no-git-tag-version`. Every package takes it from `package.json`.
2. Once it is merged, tag its commit on `main` and push that tag alone:

   ```sh
   git fetch origin main
   git tag v0.1.0 origin/main
   git push origin refs/tags/v0.1.0
   ```

3. Try the files of the draft, edit its notes, then publish it. Remove an `unsigned.apk` first: Android refuses it.

The workflow stops when the tag does not fit the version, or when its commit is not on `main`. To run it again for the same tag, delete the draft first.

Android's version code comes from the version: `x × 1000000 + y × 1000 + z`, so 1000 for 0.1.0. It has to grow with each release and stay above 89, the one of the current app.

A pull request that changes the release workflows builds the same packages, unsigned, and keeps them as the artifact `release-files` of its run.

## Signing: what a maintainer has to set up

A signing step runs only when its secret exists. Until then, the file has `unsigned` in its name.

First create an [environment](https://github.com/Harmony-NG/harmony-ng-tauri/settings/environments) named `release`, with deployments limited to tags `v*`, and add the secrets there, not to the repository: no other run can then read them.

### Android

The key has to be the one that signs the current app (`harmony-hub-release.apk`). With another one, Android refuses the update, and users would have to uninstall the current app. The core repository has it in four secrets, which GitHub never shows again: whoever made the key adds the same values here, under the same names.

| Secret                      | Value                       |
| --------------------------- | --------------------------- |
| `ANDROID_KEYSTORE_BASE64`   | the keystore file in Base64 |
| `ANDROID_KEYSTORE_PASSWORD` | the keystore's password     |
| `ANDROID_KEY_ALIAS`         | the key's name in it        |
| `ANDROID_KEY_PASSWORD`      | the key's password          |

On the first signed release, compare the certificate's SHA-256 in the log of the signing step with `apksigner verify --print-certs harmony-hub-release.apk`, then install the new APK over the current app on a phone.

### Windows

[SignPath Foundation](https://signpath.org) signs open-source projects for free.

1. Read its [conditions](https://signpath.org/terms.html): among others, a "Code signing policy" on the project's page, multi-factor authentication for the team, a release that exists already, and a person who approves each request. So the first release goes out unsigned.
2. [Apply](https://signpath.org/apply) for the project.
3. On SignPath, name the project `harmony-ng-tauri` and its signing policy `release-signing`, link the trusted build system GitHub.com, and set the artifact configuration:

   ```xml
   <artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
     <zip-file>
       <pe-file path="*-setup.exe">
         <authenticode-sign/>
       </pe-file>
     </zip-file>
   </artifact-configuration>
   ```

4. In the environment `release`, add the secret `SIGNPATH_API_TOKEN` and the variable `SIGNPATH_ORGANIZATION_ID`.

The workflow then waits up to five hours for the approval. Only the installer is signed, not the program it installs.

### macOS

Without an Apple developer account, the app is not signed by a known developer: the [install guide](INSTALL.md) says how to open it. Signing it needs that account, a "Developer ID Application" certificate and a step to be written.

### Linux

The packages are not signed; `SHA256SUMS` is there to check a download.
