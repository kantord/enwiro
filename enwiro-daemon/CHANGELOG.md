# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.0.30](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.29...enwiro-daemon-v0.0.30) - 2026-11-30

### Fixed

- batch of bugfixes for `enw stale` ([#955](https://github.com/kantord/enwiro/pull/955))
- keep environments when cookbook cleanup fails ([#947](https://github.com/kantord/enwiro/pull/947))
- *(deps)* update rust crate jiff to v1 ([#927](https://github.com/kantord/enwiro/pull/927))
- *(deps)* update patch updates ([#940](https://github.com/kantord/enwiro/pull/940))

## [0.0.29](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.28...enwiro-daemon-v0.0.29) - 2026-11-25

### Fixed

- *(deps)* update patch updates ([#928](https://github.com/kantord/enwiro/pull/928))

## [0.0.28](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.27...enwiro-daemon-v0.0.28) - 2026-11-21

### Fixed

- *(deps)* update patch updates ([#923](https://github.com/kantord/enwiro/pull/923))
- *(deps)* drop unmaintained chrono (RUSTSEC-2026-0543) ([#926](https://github.com/kantord/enwiro/pull/926))

## [0.0.27](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.26...enwiro-daemon-v0.0.27) - 2026-10-27

### Fixed

- *(deps)* update patch updates ([#871](https://github.com/kantord/enwiro/pull/871))
- *(deps)* update patch updates ([#882](https://github.com/kantord/enwiro/pull/882))

### Other

- *(deps)* update rust crate proptest to v1.12.0 ([#878](https://github.com/kantord/enwiro/pull/878))

## [0.0.26](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.25...enwiro-daemon-v0.0.26) - 2026-10-03

### Added

- add `enw stale` ([#839](https://github.com/kantord/enwiro/pull/839))

### Fixed

- *(deps)* update patch updates ([#868](https://github.com/kantord/enwiro/pull/868))

## [0.0.25](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.24...enwiro-daemon-v0.0.25) - 2026-09-13

### Added

- containerization improvements ([#794](https://github.com/kantord/enwiro/pull/794))

### Fixed

- *(deps)* update rust crate dirs to v7 ([#817](https://github.com/kantord/enwiro/pull/817))

### Other

- relicense to MIT OR Apache-2.0, add cargo-deny ([#630](https://github.com/kantord/enwiro/pull/630)) ([#829](https://github.com/kantord/enwiro/pull/829))

## [0.0.24](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.23...enwiro-daemon-v0.0.24) - 2026-09-11

### Added

- greatly improve description resolution ([#805](https://github.com/kantord/enwiro/pull/805))

## [0.0.23](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.22...enwiro-daemon-v0.0.23) - 2026-08-30

### Fixed

- *(deps)* update patch updates ([#777](https://github.com/kantord/enwiro/pull/777))

## [0.0.22](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.21...enwiro-daemon-v0.0.22) - 2026-07-13

### Added

- add the concept of goal tracking ([#768](https://github.com/kantord/enwiro/pull/768))

### Fixed

- avoid silent connection errors ([#767](https://github.com/kantord/enwiro/pull/767))

## [0.0.21](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.20...enwiro-daemon-v0.0.21) - 2026-07-12

### Added

- allow combining multiple environments ([#761](https://github.com/kantord/enwiro/pull/761))
- add browser extension ([#739](https://github.com/kantord/enwiro/pull/739))
- unify metadata behavior ([#728](https://github.com/kantord/enwiro/pull/728))

### Fixed

- *(deps)* update rust crate reqwest to 0.13 ([#744](https://github.com/kantord/enwiro/pull/744))

### Other

- set up binary publishing ([#765](https://github.com/kantord/enwiro/pull/765))
- small metadta fixes ([#733](https://github.com/kantord/enwiro/pull/733))

## [0.0.20](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.19...enwiro-daemon-v0.0.20) - 2026-07-10

### Added

- allow microvms to use up to half of system ram ([#730](https://github.com/kantord/enwiro/pull/730))
- seed git identity in containers ([#727](https://github.com/kantord/enwiro/pull/727))
- allow cooking recipes that cannot be listed ([#719](https://github.com/kantord/enwiro/pull/719))

## [0.0.19](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.18...enwiro-daemon-v0.0.19) - 2026-07-08

### Fixed

- spawn the configured listen adapter when multiple ones exist ([#718](https://github.com/kantord/enwiro/pull/718))

## [0.0.18](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.17...enwiro-daemon-v0.0.18) - 2026-07-08

### Other

- updated the following local packages: enwiro-sdk, enwiro-sdk

## [0.0.17](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.16...enwiro-daemon-v0.0.17) - 2026-07-08

### Added

- autostart bridges that have this capability ([#711](https://github.com/kantord/enwiro/pull/711))

### Other

- release enwiro-gui ([#709](https://github.com/kantord/enwiro/pull/709))

## [0.0.16](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.15...enwiro-daemon-v0.0.16) - 2026-07-07

### Added

- add experimental web gui ([#692](https://github.com/kantord/enwiro/pull/692))
- add a global OCI-runtime override for microVM isolation via krun ([#694](https://github.com/kantord/enwiro/pull/694))
- let envs declare a main_folder ([#688](https://github.com/kantord/enwiro/pull/688))

### Fixed

- mount a git worktree's real path alongside its env symlink ([#690](https://github.com/kantord/enwiro/pull/690))
- *(deps)* update rust crate rand to 0.10 ([#684](https://github.com/kantord/enwiro/pull/684))

### Other

- *(deps)* pin dependencies ([#698](https://github.com/kantord/enwiro/pull/698))

## [0.0.15](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.14...enwiro-daemon-v0.0.15) - 2026-07-05

### Added

- harden claude-in-container auth and go Podman-only ([#683](https://github.com/kantord/enwiro/pull/683))
- run isolated containers as the host user ([#682](https://github.com/kantord/enwiro/pull/682))
- allow running claude from an isolated shell
- bind claude auth proxy to teh container bridge ([#678](https://github.com/kantord/enwiro/pull/678))

### Fixed

- bind-mount a git worktree's main repo into the container ([#685](https://github.com/kantord/enwiro/pull/685))
- sanitize environment names before using them as OCI image tags ([#686](https://github.com/kantord/enwiro/pull/686))

## [0.0.14](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.13...enwiro-daemon-v0.0.14) - 2026-07-02

### Added

- authenticate claude in experimental isolated containers ([#673](https://github.com/kantord/enwiro/pull/673))

## [0.0.13](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.12...enwiro-daemon-v0.0.13) - 2026-06-28

### Added

- add experimental container-based isolation (behind feature flag) ([#662](https://github.com/kantord/enwiro/pull/662))

## [0.0.12](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.11...enwiro-daemon-v0.0.12) - 2026-06-28

### Fixed

- *(deps)* update rust crate optative-process-pool to 0.0.4 ([#654](https://github.com/kantord/enwiro/pull/654))

## [0.0.11](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.10...enwiro-daemon-v0.0.11) - 2026-06-06

### Added

- deduplicate equivalent recipes across cookbooks ([#608](https://github.com/kantord/enwiro/pull/608))

## [0.0.10](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.9...enwiro-daemon-v0.0.10) - 2026-06-03

### Added

- automatically mark environments as done ([#589](https://github.com/kantord/enwiro/pull/589))

## [0.0.9](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.8...enwiro-daemon-v0.0.9) - 2026-05-25

### Fixed

- *(deps)* update rust crate optative-process-pool to 0.0.3 ([#532](https://github.com/kantord/enwiro/pull/532))
- validate plugin names ([#529](https://github.com/kantord/enwiro/pull/529))

## [0.0.8](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.7...enwiro-daemon-v0.0.8) - 2026-05-25

### Added

- add `enw mark` command for manual status tracking ([#515](https://github.com/kantord/enwiro/pull/515))

## [0.0.7](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.6...enwiro-daemon-v0.0.7) - 2026-05-24

### Added

- add `enw info --json` ([#509](https://github.com/kantord/enwiro/pull/509))
- pilot IPC for daemon

## [0.0.6](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.5...enwiro-daemon-v0.0.6) - 2026-05-23

### Added

- *(daemon)* unified listen-driven cookbook/adapter pool ([#498](https://github.com/kantord/enwiro/pull/498))

## [0.0.5](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.4...enwiro-daemon-v0.0.5) - 2026-05-20

### Added

- replace show-path with prep ([#478](https://github.com/kantord/enwiro/pull/478))
- allow project-level config overrides ([#469](https://github.com/kantord/enwiro/pull/469))

## [0.0.4](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.3...enwiro-daemon-v0.0.4) - 2026-05-17

### Added

- retain recipe id in EnvStats ([#460](https://github.com/kantord/enwiro/pull/460))

## [0.0.3](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.2...enwiro-daemon-v0.0.3) - 2026-05-17

### Fixed

- *(deps)* update rust crate signal-hook to 0.4 ([#420](https://github.com/kantord/enwiro/pull/420))

## [0.0.2](https://github.com/kantord/enwiro/compare/enwiro-daemon-v0.0.1...enwiro-daemon-v0.0.2) - 2026-05-15

### Added

- move daemon to new binary
