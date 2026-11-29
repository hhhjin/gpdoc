# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0](https://github.com/hhhjin/gpdoc/compare/gpdoc-core-v0.2.0...gpdoc-core-v0.3.0) - 2026-11-29

### Added

- *(code-block)* [**breaking**] bundle theme-aware syntax highlighting

Custom highlighters now return `SyntaxToken.kind` in place of `SyntaxToken.color`. Renderers map each kind to a theme color.

## [0.2.0](https://github.com/hhhjin/gpdoc/compare/gpdoc-core-v0.1.0...gpdoc-core-v0.2.0) - 2026-11-25

### Added

- *(plugins)* [**breaking**] support typed shortcut, rule, and hook customization
- *(drag-handle)* [**breaking**] support dragging blocks across containers

## 0.1.0

- Initial release.
