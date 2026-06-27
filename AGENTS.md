# Water IME — Agent Guide

## Project

Rust IME engine (workspace `edition = "2024"`, resolver `"3"`). Linux-first,
inspired by librime. Phase 1 complete — framework, pinyin scheme, CLI tool.

## Workspace

| Crate | Path | Role |
|-------|------|------|
| `wim-core` | `crates/wim-core/` | Engine + pipeline + components + dicts |
| `wim-sys` | `crates/wim-sys/` | **Stub** — no C exports yet |
| `wim-cli` | `crates/wim-cli/` | Interactive CLI test harness |

## Documentation sources

| File | What it covers |
|------|----------------|
| `docs/STRUCTURE.md` | Module tree, data-flow diagram, component table, config format |
| `docs/USAGE.md` | CLI commands, schema format, dictionary format, end-to-end walkthrough |
| `docs/DESIGN.md` | Architecture rationale, trait hierarchy, dependency choices, roadmap |

**Keep them in sync** — when you add modules, components, config fields, or
change data flow, update the relevant doc file in the same PR.

```sh
cargo test                     # all unit tests (no integration tests)
cargo test -p wim-core         # single crate
cargo run -p wim-cli -- ./wim-config  # interactive CLI
```

No CI, no rustfmt/clippy config. Nix flake provides the dev shell.

## Config layout

Config dir (default `~/.config/wim/`):

```
<config-dir>/
├── default.toml              # default_schema = "pinyin"
└── schemas/<schema_id>/
    ├── schema.toml           # [meta], [engine], [switches], [translator.*]
    └── <dict_file>.toml      # [[entry]] { code, text, weight }
```

`wim-config/` in repo root is a runnable example.

## Architecture

- `Engine::new(config_dir: &Path)` → loads config, scans `schemas/*/schema.toml`,
  builds a `Pipeline` of components registered by matching name strings against
  a hardcoded `match` in `Engine::create_*` (engine.rs:95-150).
- `process_key(KeyEvent) -> EngineOutput` is the main entry.
- Schema `[translator.pinyin_translator]` creates `{"translator": {"pinyin_translator": …}}`
  via `#[serde(flatten)]` — read it with `.get("translator").and_then(|v| v.get("pinyin_translator"))`.
- `Processor`, `Segmentor`, `Translator` extend `Component: Debug + Send + Sync`.
  Processors: first-to-not-PassThrough wins. Segmentors/translators: accumulate.
- Built-in `builtin_echo` schema always available (F1 toggle between it and default).
- Dict load: TOML `[[entry]]` or TSV `code\ttext\tweight`, based on extension.

## Coding style

- **Doc comments on everything public** (`///` items, `//!` modules). No inline `//` comments.
- `new()` + `Default` + `#[derive(Debug)]` on every component/struct.
- Tests co-located in `#[cfg(test)] mod tests` in every source file.
- Test fixtures: `tempfile::tempdir()`, `dummy_ctx()`/`dummy_schema()` helpers.
- Trait impls separate from struct impls: `impl Component for X` then `impl Processor for X`.
- `use super::*` for sibling modules, `use crate::foo::Bar` for cross-module.
- Add a new component: implement `Component` + role trait, add `"name" => Some(Box::new(X::new()))` in the matching `Engine::create_*`.
- Update `docs/STRUCTURE.md`, `docs/USAGE.md`, and `docs/DESIGN.md` when adding
  modules, components, config fields, or changing data flow.

## Performance & best practices

Hot path is `Engine::process_key()` — every key event goes through it.

- **`build_context()` clones the entire `Schema` on every key event** (engine.rs:143
  `schema.clone()`). Prefer `Arc<Schema>` or caching when adding schema features.
  `Context` itself is rebuilt per key even though the schema rarely changes.
- **`PinyinSegmentor::segment()` allocates a String per candidate attempt**
  (pinyin_segmentor.rs:93 `chars[pos..pos+len].iter().collect()`). For hot loops,
  compare chars directly against `&[&str]` or use a prefix filter.
- **`TrieDict::lookup()` clones all entries** (trie.rs:152 `node.entries.clone()`).
  Returns `Vec<DictEntry>` — each lookup allocates. Consider exposing `&[DictEntry]`
  for read-only paths, or pre-allocating.
- **Recursive `collect_all()`** (trie.rs:129) — stack depth = trie depth. For very
  large dicts or deep codes, switch to iterative traversal.
- **Prefer `&Path` over `&PathBuf`** in fn signatures (e.g. `PinyinTranslator::new`
  takes `&PathBuf` — should be `&Path` or `impl AsRef<Path>`).
- **`Session::status()` clones `composing` and `candidates`** (session.rs:98-107).
  Acceptable for snapshotting but costs on every keystroke output.
- **No `#[allow(...)]`** anywhere. Keep clippy-clean with the default config.
- **Public fields** are used pervasively (`pub composing`, `pub candidates`, etc.)
  — consistent with the codebase, but consider accessors for new types.
- **New translator config**: accessed as
  `schema.translator_configs.get("translator").and_then(|v| v.get("your_name"))`.
  TOML key `[translator.your_name]`.
- **`ProcessResult::PassThrough`** is the default — only handle what you consume.
  Unhandled keys fall through to engine fallback (lowercase → composing).
