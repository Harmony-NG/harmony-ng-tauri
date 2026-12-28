# Install the app

Take the file of your system from the [releases](https://github.com/Harmony-NG/harmony-ng-tauri/releases):

| System                                               | File ends with                 |
| ---------------------------------------------------- | ------------------------------ |
| macOS 13.3 or later, Apple silicon and Intel         | `macos-universal….zip`         |
| Windows 10 or 11, 64-bit                             | `windows-x64-setup….exe`       |
| Linux, 64-bit PC, as recent as Ubuntu 24.04 or later | `linux-x64.deb` or `.AppImage` |
| Android 7 or later, 64-bit ARM                       | `android-arm64.apk`            |

`SHA256SUMS` holds the checksum of each file: `sha256sum --check --ignore-missing SHA256SUMS` on Linux, `shasum -a 256 <file>` on macOS, `Get-FileHash <file>` on Windows.

A file with `unsigned` in its name carries no publisher's signature, so the system warns about it. Open one only if it comes from the releases above and its checksum fits.

## Open the unsigned app on macOS

1. Open the `.zip`, and move Harmony-NG to the Applications folder.
2. Open it. macOS says it could not check the app: close the message.
3. In System Settings > Privacy & Security, scroll down and click **Open Anyway** next to Harmony-NG.
4. Confirm with **Open**.

macOS remembers the choice, until the next version of the app. When it asks for access to the local network, allow it: the app needs it to reach the Hub.

## Open the unsigned installer on Windows

When SmartScreen says it protected your PC, click **More info**, then **Run anyway**.

## Android

Android installs signed apps only: an `unsigned.apk` cannot be installed. Allow your browser or file manager to install apps when Android asks.

On Android 17 or later, the app asks for access to nearby devices when it starts: allow it, the app needs it to reach the Hub.
