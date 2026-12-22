# Harmony-NG Tauri app

The official app for [Harmony-NG](https://github.com/Harmony-NG/harmony-ng), the open firmware for Logitech Harmony Hubs and remotes, built with [Svelte](https://svelte.dev/) and [Tauri](https://tauri.app/).

It is one of the two official app projects agreed in [discussion #314](https://github.com/Harmony-NG/harmony-ng/discussions/314). The other one, built with GPUI and SwiftUI, is [harmony-ng-apps](https://github.com/Harmony-NG/harmony-ng-apps). Both get an equal place in the main README, and users pick the one that suits them.

## Status

Work in this repository has not started yet. Until it does, the web UI (`app/ui`), the `hng-core` library, the `hng` CLI and the Hub installer live in the [core repository](https://github.com/Harmony-NG/harmony-ng) under `app/`.

## Maintainers

- [Triskae](https://github.com/Triskae)
- [alexdelprete](https://github.com/alexdelprete)
- [iranl](https://github.com/iranl)

## How the app relates to the core

The core repository holds the firmware, the Hub WebUI and the install and device tools (`hng-core`, `hng`). The app builds on tagged versions of the core and adapts to its APIs.

- Rooting, flashing, backup and restore go through `hng-core`. Safety rules for those steps belong in the core, with their tests; the app shows its result.
- The app only offers or links to firmware and plugins from the official Harmony-NG repositories.
- A change the core needs goes to the core repository as its own pull request first.

The ground rules shared by every official app are in [discussion #314](https://github.com/Harmony-NG/harmony-ng/discussions/314) and listed in the [harmony-ng-apps README](https://github.com/Harmony-NG/harmony-ng-apps#ground-rules).

## License

[MIT](LICENSE). Logitech, Harmony, and related marks are trademarks of Logitech Europe S.A. Harmony-NG is an independent community project, not affiliated with or endorsed by Logitech.
