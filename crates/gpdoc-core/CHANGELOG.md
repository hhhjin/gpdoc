# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0](https://github.com/hhhjin/gpdoc/compare/gpdoc-core-v0.3.0...gpdoc-core-v0.4.0) - 2026-12-10

### Other

- *(gpui)* [**breaking**] migrate the desktop editor to GPUI 0.3

## [0.3.0](https://github.com/hhhjin/gpdoc/compare/gpdoc-core-v0.2.0...gpdoc-core-v0.3.0) - 2026-12-01

### Added

- *(docs)* publish Markdown pages and an llms.txt index
- *(columns)* [**breaking**] add editable, resizable column layouts
- *(schema)* [**breaking**] declare code and isolating nodes in plugins
- *(code-block)* [**breaking**] bundle theme-aware syntax highlighting

### Fixed

- *(selection)* [**breaking**] respect disjoint ranges in block commands
- *(commands)* [**breaking**] distinguish rejected commands from inapplicable ones
- *(release)* remove duplicate Unreleased headings from changelogs

### Other

- *(core)* [**breaking**] distinguish model schema specs from plugin declarations
- *(core)* [**breaking**] rename the plain text block constructor
- *(release)* defer the prepared release
- *(release)* describe crate changes and dependency updates
- prepare release

## [0.2.0](https://github.com/hhhjin/gpdoc/compare/gpdoc-core-v0.1.0...gpdoc-core-v0.2.0) - 2026-11-25

### Added

- *(plugins)* [**breaking**] support typed shortcut, rule, and hook customization
- *(drag-handle)* [**breaking**] support dragging blocks across containers

## 0.1.0

- Initial release.
