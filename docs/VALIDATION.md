# Native build validation

Each version published on Horizon's registry is compiled into the exact Nightly it pins before it is submitted, as a player's launcher builds it. Newest first.

## 1.1.0

| | |
| --- | --- |
| Source | tag `v1.1.0` |
| Package | `loi-1.1.0.hmod`, 147595 bytes, SHA-256 `87d8953864be68b4f4cb8446fa7b48844477c712e8a8d4b125af51bad4af5696` (`cargo horizon-mod build`; `docs/` and the changelog are not packed) |
| Horizon | Nightly 2026-12-28, build `a397caeaceaf33013856fcc42e439022effa5edb` (`[native] horizon`), Minecraft 26.4.1 |
| Horizon Mixins | `4b21053b491513f3991272cca1898e39889de06c` (`[native] mixins`) |
| Launcher | horizon-launcher 0.2.149, with its own Rust |
| Tool | `cargo-horizon-mod` built from Horizon `0ee5716` |
| Host | macOS 27.2.1, aarch64-apple-darwin (Apple M4 Pro) |
| Date | 2026-12-28, 15:47 UTC |

Steps: `cargo horizon-mod check` on the package (passes: `native-1/a397cae…/4b21053…`, for 26.4.1, portable across Nightlies while the API items it uses stay unchanged), then the package copied into the instance's `horizon-native-mods/`, turned on in `horizon-mods.txt`, and built as a player builds it:

```text
$ horizon-launcher native-build --instance loi-test --version nightly-2026-12-28-a397cae --trust-native-code
Checking 1 mod
Using the mod tools for the Dec 28 update kept from an earlier build
Prebuilt game: only the mods compile (optimized)
Compiling the mods against the prebuilt game
Native mod adds 5 registry crates
Registry dependencies are native code. Their build scripts and proc macros run during compilation, before the game starts.
Build scripts: serde_core 1.0.230, serde_json 1.0.157, zmij 1.0.23
Proc macros: None
Installing the build
Your mods are built (took 4 s).
native-a397cae-be8140a27d47 built and selected for its instance.
```

The build holds `libmod_loi.dylib` (2152976 bytes, SHA-256 `555c8958bf2e66a85ef03bd03a38c861d8fd1184f4e7bfa308b13770755f1b0b`). LOI uses no mixins and declares no game internals; it has no `unsafe` code and, its tests aside, reads and writes files only through the game's own `config/loi/` service.

Unit tests: 80 passed (`cargo test`). `cargo clippy --all-targets`: no warning.

In game: played by the author on 2026-12-28, on builds `0ee5716` then `a397cae` of the Nightly; what was seen is listed in [dev.md](dev.md#verified-in-game). The package above differs from the one played by its pin (`0ee5716` before), its README, and a bound on the loot a server may send.

## 1.0.0

| | |
| --- | --- |
| Source | commit `a6569f0a332c1c9ecb0aecac5369deee7c5a0051`; `v1.0.0` adds only files that are not packed (this file, the changelog, `SECURITY.md`, `CONTRIBUTING.md` and the GitHub templates) |
| Package | `loi-1.0.0.hmod`, 98244 bytes, SHA-256 `2540a72eb4097c50eb7fa5999a6fbf41e3ab7675bebcc68b918ac8a3afd1fba6` (`cargo horizon-mod build`; `docs/` is not packed; rebuilding from the commit gives the same bytes) |
| Horizon | Nightly 2026-12-20, build `c666da0ce8ba97d5542e9d321d40f9df10455e29` (`[native] horizon`) |
| Horizon Mixins | `e59da9094f0c2fdda6c627fe9eff22dec6a906f0` (`[native] mixins`) |
| Launcher | horizon-launcher 0.2.111, Rust 1.99.1 (the launcher's own) |
| Tool | `cargo-horizon-mod` built from Horizon `c666da0` |
| Host | macOS 27.2.1, aarch64-apple-darwin (Apple M4 Pro) |
| Date | 2026-12-22, 02:37 UTC |

Steps: `cargo horizon-mod check` on the package (passes: `native-1/c666da0…/e59da90…`, for 26.3, portable across Nightlies while the API items it uses stay unchanged), then the package copied into the instance's `horizon-native-mods/`, turned on in `horizon-mods.txt`, and built as a player builds it:

```text
$ horizon-launcher native-build --instance codex-dev --version nightly-2026-12-20-c666da0 --trust-native-code
Checking 1 mod
Using the mod tools for the Dec 20 update kept from an earlier build
Prebuilt game: only the mods compile (optimized)
Compiling the mods against the prebuilt game
Native mod adds 5 registry crates
Registry dependencies are native code. Their build scripts and proc macros run during compilation, before the game starts.
Build scripts: serde_core 1.0.230, serde_json 1.0.157, zmij 1.0.23
Proc macros: None
Installing the build
Your mods are built (took 4 s).
native-c666da0-57ec92d01e70 built and selected for its instance.
```

Exit status 0. The build holds `libmod_loi.dylib` (1265072 bytes, SHA-256 `1b5dcdc1473917869a37330854f707f124e3e8bf54f22453b397a16eaf6f56bb`). The build log has no warning. LOI uses no mixins and declares no game internals.

Unit tests: 38 passed (`cargo test`). `cargo clippy --all-targets`: no warning.

In game: 1.0.0 was played on Horizon's developer build of 2026-12-03 (`8c40222`, Nightly 2026-12-03, not published for macOS), where the features listed in [dev.md](dev.md#verified-in-game) were checked; the source has not changed since, apart from the give mode wording. On 2026-12-22 the same package was then played on Nightly 2026-12-20 (build `native-c666da0-57ec92d01e70`, launcher 0.2.111): the item list and bookmarks, the uses of stone (4 recipes per page), the settings popup, R on an inventory slot in a crafting table, and the "+", which moved 4 oak planks into the crafting table's grid with a crafting table as the result.
