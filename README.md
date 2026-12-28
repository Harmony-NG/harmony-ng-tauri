# Harmony-NG Tauri app

The official app for [Harmony-NG](https://github.com/Harmony-NG/harmony-ng), the open firmware for Logitech Harmony Hubs and remotes, built with [Svelte](https://svelte.dev/) and [Tauri](https://tauri.app/).

It is one of the two official app projects agreed in [discussion #314](https://github.com/Harmony-NG/harmony-ng/discussions/314). The other one, built with GPUI and SwiftUI, is [harmony-ng-apps](https://github.com/Harmony-NG/harmony-ng-apps). Both get an equal place in the main README, and users pick the one that suits them.

## Status

A first version for macOS: it shows the [web app](https://github.com/Harmony-NG/harmony-ng/tree/main/app/ui) of the core repository, finds the Hubs announced on the network or connects to one by its address, and controls it, with live updates. It is not released yet; [`docs/RELEASES.md`](docs/RELEASES.md) says how it will be, and [`docs/INSTALL.md`](docs/INSTALL.md) how to install it. CI also builds it for Linux, where it has not been tried yet, and for Windows, where it controls a Hub. The Android app has only been tried in an emulator, against a simulated Hub.

A menu in the macOS menu bar, or in the Windows or Linux tray, starts the active Hub's activities without the window. It has only been tried on macOS.

Known limit: the web app lets go of its connection while its window is hidden, and connects again when it is shown. The menu keeps its own.

## Build it

You need Node.js 22.22 or later, Rust, and the system's WebView with its build tools: on macOS the Xcode command line tools, on Linux `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev` and `libayatana-appindicator3-dev`, on Windows the Microsoft C++ build tools (WebView2 comes with Windows 10 and 11).

```sh
npm ci
npm run dev   # the app, in a debug build
npm run app   # macOS: src-tauri/target/release/bundle/macos/Harmony-NG.app
npx tauri build --bundles deb   # Linux: a .deb in src-tauri/target/release/bundle/deb
npx tauri build --no-bundle     # Windows: src-tauri/target/release/harmony-ng.exe
npx tauri android build --debug --apk --target aarch64   # Android: an APK in src-tauri/gen/android/app/build/outputs/apk
```

Android also needs a JDK (21), the Android SDK with its NDK, `ANDROID_HOME` and `NDK_HOME` set to them, and `rustup target add aarch64-linux-android`. [`src-tauri/gen/android`](src-tauri/gen/android) is the project Tauri generates once, with our changes; what each build generates again is ignored by Git. A debug build installs next to the current app (`com.harmony.hubcontrol.debug`); a release one is [signed by the release workflow](docs/RELEASES.md#android), and must be built in a fresh clone.

`npm run fake-hub` starts a simulated Hub on `127.0.0.1:8089` and prints each request it gets. With `-- --password <password>` it asks for a sign-in as `admin`. Type `down`, `up`, `start 1001` or `off` to change its state.

`cargo test -- --ignored` in `src-tauri` also finds a Hub announced with the system's `dns-sd` (macOS, multicast needed).

Checks: `npm run format:check`, `npm run lint`, `npm run check` and `npm test`, then `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test` in `src-tauri` (after `npm run build`, whose output they embed).

### The version of the core

[`core.json`](core.json) names the commit of the core repository that the app is built on, in full (40 characters), or a release tag of the web app (`ui-v0.1.0`): to move, change `ref`. `hng-core`, used for discovery, comes from the same commit through Cargo, so `rev` in `src-tauri/Cargo.toml` changes with it, then `cargo update -p hng-core`; the build stops when `src-tauri/Cargo.lock` names another commit than `core.json`. With tags, `hng-core` has its own (`tag = "hng-core-v0.1.0"`), and the two are not compared. `npm run build:ui`, which the commands above run, fetches `app/ui` at that ref into `.core/`, installs its locked dependencies and builds it with its own build script. Nothing in it is changed.

## How it works

The Hub [refuses requests](https://github.com/Harmony-NG/harmony-ng/blob/main/docs/API.md) that carry the `Origin` of another web site, and a Tauri window has such an origin. So a small script, the bridge ([`src/`](src)), runs before the web app and replaces the page's `fetch` and `WebSocket` for the Hubs the user added. Both then go through Rust ([`src-tauri/src/hub`](src-tauri/src/hub)), which sends no `Origin`. The Tauri plugins for HTTP and WebSocket are not used: their limits are fixed when the app is built, while the Hub's address is only known once the user types it.

- **Reachable addresses:** the Rust side refuses any origin other than the Hubs saved, or typed in the Hub form, since the app started. It follows no redirect, keeps no cookie and uses no proxy. It learns them from the page, so this guards against mistakes, not against hostile code in the page; the next point does.
- **The page:** its content security policy runs only the bundled scripts and lets them connect only to the app itself and to the online catalogues of the web app (jsDelivr and GitHub). The window has no permission other than the app's own commands, and never shows another page: links open in the browser.
- **Saving a file:** a backup the web app downloads is written where the user chooses, in the system's save dialog, or its document picker on Android. The page only gives the name and the content, part by part; it learns no path and reaches no other file. On desktop the content goes to a temporary file next to the chosen one, and takes its place only once it is whole; if the app is killed before that, this `.harmony-ng-*` file stays there with part of the backup, secrets included. On Android a file that could not be finished is removed, and a replaced one is not brought back. Opening a file is the webview's own file chooser.
- **The tray menu** ([`src-tauri/src/tray`](src-tauri/src/tray)), not on Android: it has its own WebSocket to the active Hub, on the same transport and under the same rules, so it is one more client there. The page tells it the Hub, its token and the language each time one changes. On macOS, closing the window leaves the app in the menu bar and the Dock; on Windows and Linux it quits the app, and minimising the window keeps the menu. On Linux, the tray needs `libayatana-appindicator3`, which the `.deb` asks for: without it, the app does not start. On GNOME, it also needs the AppIndicator extension, which Ubuntu has.
- **Discovery:** the Hubs that announce themselves over mDNS (`_harmony-ng._tcp`) are found with `hng-core` and listed by the web app; none is asked anything until the user adds it. macOS asks once for access to the local network; Android needs a multicast lock, held during a search only. A Hub the search misses can still be added by its address.
- **Tokens:** kept by the web app for each Hub, in the window's local storage. The Rust side holds the active Hub's in memory for the tray menu, stores and logs nothing, and its errors name no address.
- **TLS:** `https` Hubs are checked against the system's certificates. Plain `http` is accepted, as in the web app.

### On Android

- **Identifier:** `com.harmony.hubcontrol`, the one of the current Android app, so that a release signed with its key can replace it in place.
- **Versions:** Android 7 (API 24) or later, the oldest Tauri supports; the current app also runs on Android 6. The web app itself needs a WebView of version 111 or later, which the Play Store keeps up to date.
- **Local network:** since Android 17 the user has to allow it ("Nearby devices"). The app asks at its start; until it is allowed, nothing is sent to a Hub, and a screen says why and asks again.
- **Page address:** `http://tauri.localhost`. Its storage holds the Hubs and their tokens, so changing it would lose them. Android's own network stack may not use plain `http`: only the Rust side does, for the Hubs added.
- **Phone:** the page keeps clear of the system bars, the cutout and the keyboard, and the bars take its colour. Back closes what is open on top, then goes back, then leaves the app running behind.
- **Remote:** while the running activity's keypad is on screen, the phone's volume keys press its volume keys; elsewhere they keep their usual role. A key on screen gives a short vibration, if the phone's touch feedback is on.

## Maintainers

- [Triskae](https://github.com/Triskae)
- [alexdelprete](https://github.com/alexdelprete)
- [iranl](https://github.com/iranl)

## How the app relates to the core

The core repository holds the firmware, the Hub WebUI and the install and device tools (`hng-core`, `hng`). The app builds on a fixed version of the core and adapts to its APIs.

- Rooting, flashing, backup and restore go through `hng-core`. Safety rules for those steps belong in the core, with their tests; the app shows its result.
- The app only offers or links to firmware and plugins from the official Harmony-NG repositories.
- A change the core needs goes to the core repository as its own pull request first.

The ground rules shared by every official app are in [discussion #314](https://github.com/Harmony-NG/harmony-ng/discussions/314) and listed in the [harmony-ng-apps README](https://github.com/Harmony-NG/harmony-ng-apps#ground-rules).

## License

[MIT](LICENSE). Logitech, Harmony, and related marks are trademarks of Logitech Europe S.A. Harmony-NG is an independent community project, not affiliated with or endorsed by Logitech.
