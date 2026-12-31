# Changelog

## [0.1.2](https://github.com/upayanmazumder/kreo-hub-linux/compare/v0.1.1...v0.1.2) (2026-12-31)


### Bug Fixes

* **core:** kept music capture on the default output ([#44](https://github.com/upayanmazumder/kreo-hub-linux/issues/44)) ([061a7a2](https://github.com/upayanmazumder/kreo-hub-linux/commit/061a7a206f43cc16620d487af2f0d273921552c7)), refs [#43](https://github.com/upayanmazumder/kreo-hub-linux/issues/43)

## [0.1.1](https://github.com/upayanmazumder/kreo-hub-linux/compare/v0.1.0...v0.1.1) (2026-12-30)


### Bug Fixes

* **core:** restored music lighting after a PipeWire restart ([#35](https://github.com/upayanmazumder/kreo-hub-linux/issues/35)) ([120b5ee](https://github.com/upayanmazumder/kreo-hub-linux/commit/120b5ee0591679ba69c6673b2467f65f9cc1e67b))
* **wine:** moved music capture to the new default output ([#40](https://github.com/upayanmazumder/kreo-hub-linux/issues/40)) ([fc74cbf](https://github.com/upayanmazumder/kreo-hub-linux/commit/fc74cbf786449bee8ba449a14df6d104d3387915))

## 0.1.0 (2026-12-30)


### Features

* **cli:** added the kreo-hub command line ([#21](https://github.com/upayanmazumder/kreo-hub-linux/issues/21)) ([a730f6a](https://github.com/upayanmazumder/kreo-hub-linux/commit/a730f6aee361d11c9e2a90c5d7dad1bc30d9a90f)), refs [#7](https://github.com/upayanmazumder/kreo-hub-linux/issues/7)
* **contrib:** added Quickshell and Hyprland snippets ([#29](https://github.com/upayanmazumder/kreo-hub-linux/issues/29)) ([73431ad](https://github.com/upayanmazumder/kreo-hub-linux/commit/73431adecf52b3cb11d60fd1ca002213cee4f9c7))
* **core:** added the controller state machine ([#17](https://github.com/upayanmazumder/kreo-hub-linux/issues/17)) ([723e712](https://github.com/upayanmazumder/kreo-hub-linux/commit/723e71226111a489b5f6e552ab635b72db90c590)), refs [#5](https://github.com/upayanmazumder/kreo-hub-linux/issues/5)
* **daemon:** added kreo-hubd ([#20](https://github.com/upayanmazumder/kreo-hub-linux/issues/20)) ([f1c9966](https://github.com/upayanmazumder/kreo-hub-linux/commit/f1c9966762f1f0d1040e2a723f7f844bb3f81da9))
* **helper:** built the Hub helper as a Windows executable ([#15](https://github.com/upayanmazumder/kreo-hub-linux/issues/15)) ([d38891d](https://github.com/upayanmazumder/kreo-hub-linux/commit/d38891d1faf8034e5860c6249e068818f5b4b737))
* **ipc:** defined the KreoHub1 D-Bus interface ([#16](https://github.com/upayanmazumder/kreo-hub-linux/issues/16)) ([ae6ee2b](https://github.com/upayanmazumder/kreo-hub-linux/commit/ae6ee2bd1c85b4b50962639a02b04283843a2a08))
* **settings:** added the GTK settings app ([#31](https://github.com/upayanmazumder/kreo-hub-linux/issues/31)) ([43326fa](https://github.com/upayanmazumder/kreo-hub-linux/commit/43326fa3e2d11224a38940b178a21cf15335abc1)), refs [#9](https://github.com/upayanmazumder/kreo-hub-linux/issues/9)
* **tray:** added the tray menu ([#30](https://github.com/upayanmazumder/kreo-hub-linux/issues/30)) ([37ea6a6](https://github.com/upayanmazumder/kreo-hub-linux/commit/37ea6a67e881a08592278411f64444df66e7b1c3))
* **wine:** added Hub setup and the Wine launcher ([#18](https://github.com/upayanmazumder/kreo-hub-linux/issues/18)) ([a900b5c](https://github.com/upayanmazumder/kreo-hub-linux/commit/a900b5c12ec9abeeb2b5c0a9a40d4a1fb84a4081))


### Bug Fixes

* **core:** used the stored music effect and restarted a closed Hub ([#27](https://github.com/upayanmazumder/kreo-hub-linux/issues/27)) ([5737ad1](https://github.com/upayanmazumder/kreo-hub-linux/commit/5737ad15b145bb14521961acf9dfef026be5a5d6))
* **helper:** saved lighting presets to the keyboard ([#23](https://github.com/upayanmazumder/kreo-hub-linux/issues/23)) ([9bc06c2](https://github.com/upayanmazumder/kreo-hub-linux/commit/9bc06c27f1e0256c5b60bcb75af70db276e16774))
* **helper:** waited for the lighting save to finish ([#25](https://github.com/upayanmazumder/kreo-hub-linux/issues/25)) ([bf9dd38](https://github.com/upayanmazumder/kreo-hub-linux/commit/bf9dd38496da83d494f0d8bc321264c426a520ca)), refs [#24](https://github.com/upayanmazumder/kreo-hub-linux/issues/24)
