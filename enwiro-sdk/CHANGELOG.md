# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.14.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.13.3...enwiro-sdk-v0.14.0) - 2026-11-30

### Fixed

- batch of bugfixes for `enw stale` ([#955](https://github.com/kantord/enwiro/pull/955))
- *(deps)* update patch updates ([#948](https://github.com/kantord/enwiro/pull/948))
- keep environments when cookbook cleanup fails ([#947](https://github.com/kantord/enwiro/pull/947))
- report bare-string cookbook prune output as a failed cleanup ([#946](https://github.com/kantord/enwiro/pull/946))
- *(deps)* update patch updates ([#944](https://github.com/kantord/enwiro/pull/944))
- *(deps)* update patch updates ([#940](https://github.com/kantord/enwiro/pull/940))

### Other

- fix flaky "text file busy" failure in cookbook client tests ([#951](https://github.com/kantord/enwiro/pull/951))

## [0.13.3](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.13.2...enwiro-sdk-v0.13.3) - 2026-11-25

### Fixed

- *(deps)* update patch updates ([#937](https://github.com/kantord/enwiro/pull/937))
- *(deps)* update patch updates ([#928](https://github.com/kantord/enwiro/pull/928))

### Other

- *(deps)* update rust crate rstest to v0.29.0 ([#939](https://github.com/kantord/enwiro/pull/939))

## [0.13.2](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.13.1...enwiro-sdk-v0.13.2) - 2026-11-21

### Fixed

- *(deps)* update patch updates ([#923](https://github.com/kantord/enwiro/pull/923))
- *(deps)* update rust crate chumsky to 0.14.1 ([#920](https://github.com/kantord/enwiro/pull/920))
- *(deps)* update patch updates ([#911](https://github.com/kantord/enwiro/pull/911))
- *(deps)* update rust crate toml to 1.2.0 ([#906](https://github.com/kantord/enwiro/pull/906))

## [0.13.1](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.13.0...enwiro-sdk-v0.13.1) - 2026-10-27

### Fixed

- *(deps)* update patch updates ([#871](https://github.com/kantord/enwiro/pull/871))
- *(deps)* update patch updates ([#882](https://github.com/kantord/enwiro/pull/882))

### Other

- *(deps)* update rust crate proptest to v1.12.0 ([#878](https://github.com/kantord/enwiro/pull/878))
- *(deps)* update rust crate rstest to v0.28.0 ([#881](https://github.com/kantord/enwiro/pull/881))

## [0.13.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.12.2...enwiro-sdk-v0.13.0) - 2026-10-03

### Added

- add `enw stale` ([#839](https://github.com/kantord/enwiro/pull/839))

### Fixed

- *(deps)* update patch updates ([#868](https://github.com/kantord/enwiro/pull/868))
- keep env and report outcome when cookbook keeps worktree ([#862](https://github.com/kantord/enwiro/pull/862))
- enw stale prune reports empty results, recipe fallback ([#842](https://github.com/kantord/enwiro/pull/842))

## [0.12.2](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.12.1...enwiro-sdk-v0.12.2) - 2026-09-13

### Added

- containerization improvements ([#794](https://github.com/kantord/enwiro/pull/794))

### Fixed

- *(deps)* update rust crate dirs to v7 ([#817](https://github.com/kantord/enwiro/pull/817))

### Other

- relicense to MIT OR Apache-2.0, add cargo-deny ([#630](https://github.com/kantord/enwiro/pull/630)) ([#829](https://github.com/kantord/enwiro/pull/829))
- *(deps)* update rust crate rstest to v0.27.0 ([#814](https://github.com/kantord/enwiro/pull/814))

## [0.12.1](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.12.0...enwiro-sdk-v0.12.1) - 2026-09-11

### Added

- greatly improve description resolution ([#805](https://github.com/kantord/enwiro/pull/805))

## [0.12.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.11.0...enwiro-sdk-v0.12.0) - 2026-07-13

### Added

- add the concept of goal tracking ([#768](https://github.com/kantord/enwiro/pull/768))

## [0.11.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.10.3...enwiro-sdk-v0.11.0) - 2026-07-12

### Added

- allow combining multiple environments ([#761](https://github.com/kantord/enwiro/pull/761))
- add browser extension ([#739](https://github.com/kantord/enwiro/pull/739))
- unify metadata behavior ([#728](https://github.com/kantord/enwiro/pull/728))

### Fixed

- run test fixture scripts via sh to avoid ETXTBSY flake ([#745](https://github.com/kantord/enwiro/pull/745))

### Other

- small metadta fixes ([#733](https://github.com/kantord/enwiro/pull/733))

## [0.10.3](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.10.2...enwiro-sdk-v0.10.3) - 2026-07-10

### Added

- allow cooking recipes that cannot be listed ([#719](https://github.com/kantord/enwiro/pull/719))

## [0.10.2](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.10.1...enwiro-sdk-v0.10.2) - 2026-07-08

### Fixed

- spawn the configured listen adapter when multiple ones exist ([#718](https://github.com/kantord/enwiro/pull/718))

## [0.10.1](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.10.0...enwiro-sdk-v0.10.1) - 2026-07-08

### Added

- make activitywatch adapter framework-agnostic ([#714](https://github.com/kantord/enwiro/pull/714))

## [0.10.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.9.0...enwiro-sdk-v0.10.0) - 2026-07-08

### Added

- autostart bridges that have this capability ([#711](https://github.com/kantord/enwiro/pull/711))

### Other

- release enwiro-gui ([#709](https://github.com/kantord/enwiro/pull/709))

## [0.9.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.8.1...enwiro-sdk-v0.9.0) - 2026-07-07

### Added

- add experimental web gui ([#692](https://github.com/kantord/enwiro/pull/692))

### Other

- *(deps)* pin dependencies ([#698](https://github.com/kantord/enwiro/pull/698))

## [0.8.1](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.8.0...enwiro-sdk-v0.8.1) - 2026-07-05

### Fixed

- bind-mount a git worktree's main repo into the container ([#685](https://github.com/kantord/enwiro/pull/685))

## [0.8.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.7.0...enwiro-sdk-v0.8.0) - 2026-06-28

### Added

- add experimental container-based isolation (behind feature flag) ([#662](https://github.com/kantord/enwiro/pull/662))

## [0.7.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.6.0...enwiro-sdk-v0.7.0) - 2026-06-06

### Added

- deduplicate equivalent recipes across cookbooks ([#608](https://github.com/kantord/enwiro/pull/608))

## [0.6.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.5.1...enwiro-sdk-v0.6.0) - 2026-06-03

### Added

- automatically mark environments as done ([#589](https://github.com/kantord/enwiro/pull/589))

## [0.5.1](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.5.0...enwiro-sdk-v0.5.1) - 2026-05-25

### Fixed

- validate plugin names ([#529](https://github.com/kantord/enwiro/pull/529))

## [0.5.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.4.2...enwiro-sdk-v0.5.0) - 2026-05-25

### Added

- add `enw mark` command for manual status tracking ([#515](https://github.com/kantord/enwiro/pull/515))

## [0.4.2](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.4.1...enwiro-sdk-v0.4.2) - 2026-05-24

### Added

- add `enw info --json` ([#509](https://github.com/kantord/enwiro/pull/509))
- pilot IPC for daemon

## [0.4.1](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.4.0...enwiro-sdk-v0.4.1) - 2026-05-23

### Added

- *(daemon)* unified listen-driven cookbook/adapter pool ([#498](https://github.com/kantord/enwiro/pull/498))

## [0.4.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.3.1...enwiro-sdk-v0.4.0) - 2026-05-20

### Added

- allow project-level config overrides ([#469](https://github.com/kantord/enwiro/pull/469))

### Other

- *(sdk)* replace shell-script fixtures with prebuilt fake-plugin  ([#479](https://github.com/kantord/enwiro/pull/479))

## [0.3.1](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.3.0...enwiro-sdk-v0.3.1) - 2026-05-17

### Added

- add command runner feature ([#406](https://github.com/kantord/enwiro/pull/406))

## [0.3.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.2.3...enwiro-sdk-v0.3.0) - 2026-05-17

### Added

- gate gear entries behind explicit -y confirmation ([#400](https://github.com/kantord/enwiro/pull/400))

### Fixed

- *(deps)* update strum monorepo to 0.28.0 ([#421](https://github.com/kantord/enwiro/pull/421))

## [0.2.2](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.2.1...enwiro-sdk-v0.2.2) - 2026-05-13

### Other

- move client and plugin modules into enwiro-sdk
- consolidate atomic_write helper in enwiro-sdk

## [0.2.1](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.2.0...enwiro-sdk-v0.2.1) - 2026-05-11

### Other

- move shared types to sdk create ([#353](https://github.com/kantord/enwiro/pull/353))

## [0.2.0](https://github.com/kantord/enwiro/compare/enwiro-sdk-v0.1.0...enwiro-sdk-v0.2.0) - 2026-05-10

### Added

- allow recipe gear to run linux gui apps ([#344](https://github.com/kantord/enwiro/pull/344))
