# Water IME (wim)

A Rust input method engine library — pure, schema-driven, and extensible.

Water IME provides a cross-platform IME engine (similar to librime) with a clean pipeline architecture. Frontends communicate through a simple `process_key()` interface, while input schemes are fully configurable via TOML files.

## Project Status

**Phase 1 complete**: Framework, Pinyin input scheme, CLI test tool. C API and Linux frontend integration coming next.

## Architecture

```
                        wim-core
              (Engine + Pipeline + Components)
                    │            │
              wim-sys          wim-cli
           (C API stub)    (CLI test tool)
```

- **wim-core**: Engine library with processing pipeline
- **wim-sys**: C API bindings for frontends (fcitx5, ibus)
- **wim-cli**: Interactive command-line test harness

## Quick Start

```bash
# Run tests
cargo test

# Run CLI with example config
cargo run -p wim-cli -- ./wim-config
```

## Configuration

Place input scheme configurations under `~/.config/wim/`:

```
~/.config/wim/
├── default.toml         # Default scheme selection
└── schemas/pinyin/
    ├── schema.toml      # Scheme definition
    └── pinyin.dict.toml # Dictionary data
```

## Documentation

- [User Guide (English)](docs/USAGE.md) — Complete usage instructions
- [用户指南 (中文)](docs/USAGE.zh.md) — 完整使用说明
- [Design Document](docs/DESIGN.md) — Architecture design and rationale
- [Project Structure](docs/STRUCTURE.md) — Detailed module layout
