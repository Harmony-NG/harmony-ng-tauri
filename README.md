# Harmony-NG Tauri app

The official app for [Harmony-NG](https://github.com/Harmony-NG/harmony-ng), the open firmware for Logitech Harmony Hubs and remotes, built with [Svelte](https://svelte.dev/) and [Tauri](https://tauri.app/).

It is one of the two official app projects agreed in [discussion #314](https://github.com/Harmony-NG/harmony-ng/discussions/314). The other one, built with GPUI and SwiftUI, is [harmony-ng-apps](https://github.com/Harmony-NG/harmony-ng-apps). Both get an equal place in the main README, and users pick the one that suits them.

## Status

A first version for macOS: it shows the [web app](https://github.com/Harmony-NG/harmony-ng/tree/main/app/ui) of the core repository, finds the Hubs announced on the network or connects to one by its address, and controls it, with live updates. It is not released yet. CI also builds it for Linux, where it has not been tried yet, and for Windows, where it controls a Hub. Android comes next.

Known limit: the web app lets go of its connection while its window is hidden, and connects again when it is shown.

## Build it

You need Node.js 22.22 or later, Rust, and the system's WebView with its build tools: on macOS the Xcode command line tools, on Linux `libwebkit2gtk-4.1-dev`, `libgtk-3-dev` and `librsvg2-dev`, on Windows the Microsoft C++ build tools (WebView2 comes with Windows 10 and 11).

```sh
npm ci
npm run dev   # the app, in a debug build
npm run app   # macOS: src-tauri/target/release/bundle/macos/Harmony-NG.app
npx tauri build --bundles deb   # Linux: a .deb in src-tauri/target/release/bundle/deb
npx tauri build --no-bundle     # Windows: src-tauri/target/release/harmony-ng.exe
```

`npm run fake-hub` starts a simulated Hub on `127.0.0.1:8089` and prints each request it gets. With `-- --password <password>` it asks for a sign-in as `admin`. Type `down`, `up`, `start 1001` or `off` to change its state.

`cargo test -- --ignored` in `src-tauri` also finds a Hub announced with the system's `dns-sd` (macOS, multicast needed).

Checks: `npm run format:check`, `npm run lint`, `npm run check` and `npm test`, then `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test` in `src-tauri` (after `npm run build`, whose output they embed).

### The version of the core

[`core.json`](core.json) names the commit of the core repository that the app is built on, in full (40 characters), or a release tag of the web app (`ui-v0.1.0`): to move, change `ref`. `hng-core`, used for discovery, comes from the same commit through Cargo, so `rev` in `src-tauri/Cargo.toml` changes with it, then `cargo update -p hng-core`; the build stops when `src-tauri/Cargo.lock` names another commit than `core.json`. With tags, `hng-core` has its own (`tag = "hng-core-v0.1.0"`), and the two are not compared. `npm run build:ui`, which the commands above run, fetches `app/ui` at that ref into `.core/`, installs its locked dependencies and builds it with its own build script. Nothing in it is changed.

## How it works

The Hub [refuses requests](https://github.com/Harmony-NG/harmony-ng/blob/main/docs/API.md) that carry the `Origin` of another web site, and a Tauri window has such an origin. So a small script, the bridge ([`src/`](src)), runs before the web app and replaces the page's `fetch` and `WebSocket` for the Hubs the user added. Both then go through Rust ([`src-tauri/src/hub`](src-tauri/src/hub)), which sends no `Origin`. The Tauri plugins for HTTP and WebSocket are not used: their limits are fixed when the app is built, while the Hub's address is only known once the user types it.

- **Reachable addresses:** the Rust side refuses any origin other than the Hubs saved, or typed in the Hub form, since the app started. It follows no redirect, keeps no cookie and uses no proxy. It learns them from the page, so this guards against mistakes, not against hostile code in the page; the next point does.
- **The page:** its content security policy runs only the bundled scripts and lets them connect only to the app itself and to the online catalogues of the web app (jsDelivr and GitHub). The window has no permission other than the six commands of the Hub transport, and never shows another page: links open in the browser.
- **Discovery:** the Hubs that announce themselves over mDNS (`_harmony-ng._tcp`) are found with `hng-core` and listed by the web app; none is asked anything until the user adds it. macOS asks once for access to the local network. A Hub the search misses can still be added by its address.
- **Tokens:** kept by the web app for each Hub, in the window's local storage. The Rust side logs nothing, and its errors name no address.
- **TLS:** `https` Hubs are checked against the system's certificates. Plain `http` is accepted, as in the web app.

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
