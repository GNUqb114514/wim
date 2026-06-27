# Water IME (wim) — Design Document

## Overview

Water IME is an input method engine library written in Rust (similar to [librime](https://github.com/rime/librime)). It is designed as a pure library, exposed through a C API for frontends (fcitx5, ibus, GUI programs, etc.), with customizability on par with Rime.

**Core principles:**
- **Pure library**: Not tied to any UI or input method framework
- **Schema-driven**: Input schemes defined by configuration files
- **Simple interface**: Frontends only call `process_key()`; internals can evolve freely
- **Platform-agnostic core with Linux-first integration**

## Architecture

```
                    wim (Engine Library)

  ┌──────────┐  ┌──────────┐  ┌────────────────────┐
  │ Config   │  │ Schema   │  │  Component Registry │
  │ Loader   │→ │ Manager  │  │  (trait objects)    │
  └──────────┘  └────┬─────┘  └────────────────────┘
                      ▼
  ┌──────────────────────────────────────────────────┐
  │                 Engine                            │
  │  ┌──────────┐  ┌──────────┐  ┌───────────────┐  │
  │  │ Session  │  │ Pipeline │  │ Candidate Mgr │  │
  │  │ (state)  │→ │(handlers)│→ │ (rank/page)   │  │
  │  └──────────┘  └──────────┘  └───────────────┘  │
  └──────────────────────────────────────────────────┘
                      │
  ┌───────────────────▼──────────────────────────────┐
  │              Dictionary Layer                     │
  │  ┌────────┐  ┌────────┐  ┌──────────────────┐   │
  │  │ Trie   │  │ Table  │  │ RimeCompat       │   │
  │  │ (native)│ │ (native)│  │ (feature gate)   │   │
  │  └────────┘  └────────┘  └──────────────────┘   │
  └──────────────────────────────────────────────────┘
                      │
  ┌───────────────────▼──────────────────────────────┐
  │               C API (wim-sys)                     │
  └──────────────────────────────────────────────────┘
         ▲                           ▲
         │                           │
    fcitx5/ibus frontend      CLI test tool (wim-cli)
```

## Core Data Flow

```
KeyEvent
   │
   ▼
┌─────────────────────┐
│  Processor Chain    │  Handle special keys (toggle, select, clear)
│                     │  Consume or pass to next
└────────┬────────────┘
         │ (input pinyin character)
         ▼
┌─────────────────────┐
│  Update Session     │  Append character to composing buffer
│  (composing += 'a') │
└────────┬────────────┘
         ▼
┌─────────────────────┐
│  Segmentor Chain    │  Segment composing text
│  "nihao" →          │  "ni" + "hao"
│  ["ni","hao"]       │
└────────┬────────────┘
         ▼
┌─────────────────────┐
│  Translator Chain   │  Look up each segment in dictionaries
│  segment →          │  Return Candidate list
│  [candidates...]    │
└────────┬────────────┘
         ▼
┌─────────────────────┐
│  CandidateManager   │  Page, sort, highlight
└────────┬────────────┘
         ▼
    EngineOutput
```

## Component System

### Core Traits

```rust
pub trait Component: Debug + Send + Sync {
    fn name(&self) -> &'static str;
}

pub trait Processor: Component {
    fn process(&self, ctx: &Context, key: &KeyEvent, session: &mut Session) -> ProcessResult;
}

pub enum ProcessResult {
    Accepted,        // Key processed
    PassThrough,     // Not handled, pass to next
    Commit(String),  // Commit text
    Clear,           // Clear composing state
}

pub trait Segmentor: Component {
    fn segment(&self, ctx: &Context, session: &Session) -> Vec<Segment>;
}

pub trait Translator: Component {
    fn translate(&self, ctx: &Context, segment: &Segment) -> Vec<Candidate>;
}
```

### Registration

Phase 0-1 uses manual registration: components are constructed in `Engine::new()` based on `schema.toml`'s `[engine]` configuration. Future phases may adopt `linkme` distributed slices or an inventory mechanism.

## Dictionary System

### Dictionary Trait

```rust
pub trait Dictionary: Debug + Send + Sync {
    fn lookup(&self, code: &str) -> Vec<DictEntry>;
    fn reverse_lookup(&self, text: &str) -> Vec<String>;
    fn learn(&mut self, entry: &CommitEntry);
    fn save(&self, path: &Path) -> Result<()>;
}
```

### Built-in Formats

- **TrieDict**: Prefix tree, ideal for pinyin and other prefix-matching scenarios
- **TableDict**: Code table, ideal for wubi and other exact-encoding scenarios
- Dictionary files use text formats (TOML or TSV) in MVP; binary serialization is planned

### Rime Compatibility Layer

Gated behind a `rime-compat` feature flag. Will support loading `.dict.yaml` and `.table.bin` formats.

## C API (wim-sys)

Planned C API surface (not yet implemented):

```c
typedef struct wim_engine_t wim_engine_t;

wim_engine_t* wim_engine_new(const char* config_dir);
void wim_engine_free(wim_engine_t* engine);
wim_output_t wim_process_key(wim_engine_t* engine, uint32_t keycode, uint32_t modifiers);
wim_status_t wim_get_status(const wim_engine_t* engine);
void wim_select_candidate(wim_engine_t* engine, size_t index);
```

## Dependency Choices

| Crate | Purpose |
|-------|---------|
| serde + serde_json | Serialization |
| toml | TOML parsing |
| thiserror | Error type derive |
| log | Logging |

Future considerations: `rustc-hash`, `radix_trie`, `mlua`/`rhai`.

## Error Handling

```rust
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Config error: {0}")]
    Config(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("TOML parse error: {0}")]
    TomlParse(#[from] toml::de::Error),
    #[error("Unknown schema: {0}")]
    UnknownSchema(String),
    #[error("Dictionary error: {0}")]
    Dict(String),
}
```

## Roadmap

### Phase 0 — Framework
- ✅ Workspace + crate structure
- ✅ TOML config loading (schema directory scanning)
- ✅ Engine + Session skeleton
- ✅ Core trait definitions
- ✅ Manual component registration
- ✅ CLI test tool

### Phase 1 — Basic Components + Pinyin
- ✅ AsciiComposer (Chinese/English toggle)
- ✅ KeyBinder (special key mapping)
- ✅ PinyinSegmentor (syllable segmentation)
- ✅ PinyinTranslator (pinyin word lookup)
- ✅ Trie dictionary + text format loading
- ✅ Candidate sorting
- ✅ User dictionary
- ✅ Complete pinyin input scheme

### Phase 2 — C API + Linux Integration
- ❌ wim-sys C API
- ❌ fcitx5 / ibus adapter

### Phase 3 — Advanced Features
- ❌ Rime dictionary compatibility layer
- ❌ Schema switching
- ❌ Reverse lookup / auxiliary codes
- ❌ Fuzzy pinyin
- ❌ Custom phrases

### Future
- ❌ Python/Lua scripting
- ❌ Dynamic plugin loading
- ❌ Cross-platform (Windows/macOS)
