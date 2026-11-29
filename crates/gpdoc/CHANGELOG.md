# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0](https://github.com/hhhjin/gpdoc/compare/gpdoc-v0.2.0...gpdoc-v0.3.0) - 2026-11-29

### Added

- *(drag-handle)* [**breaking**] show customizable block previews while dragging
- *(code-block)* [**breaking**] bundle theme-aware syntax highlighting

### Fixed

- *(drop-cursor)* align top-level drop markers with block content
- *(release)* remove duplicate Unreleased headings from changelogs

## [0.2.0](https://github.com/hhhjin/gpdoc/compare/gpdoc-v0.1.0...gpdoc-v0.2.0) - 2026-11-25

### Added

- *(plugins)* [**breaking**] support typed shortcut, rule, and hook customization
- *(demo)* align the editor example with Notion and add visual comparisons
- *(drag-handle)* [**breaking**] support dragging blocks across containers

### Fixed

- *(box-selection)* update the drag rectangle and selected blocks on scroll

### Other

- Fix Linux GPUI dependencies and run Tiptap CI on pull requests
- Enable GPUI by default for gpdoc and its plugins

## 0.1.0

- Initial release.
