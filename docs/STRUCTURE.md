# Water IME (wim) — Project Structure

## Overview

Water IME is a cross-platform input method engine library written in Rust. It provides a pure-library IME engine (similar to [librime](https://github.com/rime/librime)) with a planned C API for frontends (fcitx5, ibus, GUI applications).

**Core principles:**
- **Pure library**: No UI or input method framework bindings in the core
- **Schema-driven**: Input schemes defined by TOML configuration files
- **Simple interface**: Frontends only call `process_key()`; internals can evolve freely
- **Platform-agnostic core + Linux-first integration**

---

## Workspace Layout

```
water-ime/
├── Cargo.toml                  # Workspace root (3 members)
├── Cargo.lock
├── flake.nix                   # Nix dev environment
├── .envrc                      # direnv integration
├── .gitignore
│
├── docs/
│   ├── DESIGN.md               # Design document
│   └── STRUCTURE.md            # This file
│
├── schemas/                    # Example input scheme definitions
│   └── pinyin/
│       └── schema.toml
│
├── wim-config/                 # Default user configuration directory
│   ├── default.toml            # Global defaults
│   └── schemas/pinyin/
│       ├── schema.toml         # Pinyin input scheme
│       └── pinyin.dict.toml    # Pinyin dictionary (120 entries)
│
└── crates/
    ├── wim-core/               # Engine core library
    ├── wim-sys/                # C API bindings (stub)
    └── wim-cli/                # CLI testing tool
```

---

## Crate Dependency Graph

```
    wim-cli          wim-sys
       │                │
       └──────┬─────────┘
              ▼
          wim-core
              │
     ┌────────┴────────┐
     │  (no internal   │
     │  dependencies)  │
     └─────────────────┘
```

| Crate | Description | Dependencies |
|-------|-------------|-------------|
| `wim-core` | Engine library: pipeline, components, dictionaries, config | serde, toml, thiserror, log |
| `wim-sys` | C API bindings (stub) | wim-core |
| `wim-cli` | Interactive CLI test harness | wim-core |

---

## wim-core Module Structure

```
wim-core/src/
├── lib.rs                      # Crate root: module declarations, Error enum, Result alias
├── engine.rs                   # Engine orchestrator: process_key, activate_schema
├── session.rs                  # Session state: composing buffer, candidates, history
├── pipeline.rs                 # Processing pipeline: chains of processors/segmentors/translators
├── schema.rs                   # Schema deserialization (TOML)
├── config.rs                   # Config loading: default.toml + schema directory scanning
├── key.rs                      # KeyEvent, KeyCode, Modifiers types
├── candidate.rs                # Candidate, Segment types, sorting
├── context.rs                  # Context (schema + schema_dir) passed to components
│
├── component/
│   ├── mod.rs                  # Component trait (base trait for all components)
│   ├── processor.rs            # Processor trait + ProcessResult enum
│   ├── segmentor.rs            # Segmentor trait
│   ├── translator.rs           # Translator trait
│   ├── ascii_composer.rs       # AsciiComposer: Chinese/English mode toggle
│   ├── key_binder.rs           # KeyBinder: Space/Enter/Backspace/Escape/Number handling
│   ├── pinyin_segmentor.rs     # PinyinSegmentor: syllable segmentation (greedy)
│   └── pinyin_translator.rs    # PinyinTranslator: pinyin → candidate lookup
│
└── dict/
    ├── mod.rs                  # Dictionary trait + DictEntry
    ├── trie.rs                 # TrieDict: prefix-tree dictionary
    └── table.rs                # TableDict: stub for exact-match dictionaries
```

### Module dependency graph (wim-core internal)

```
                  lib.rs
                    │
        ┌───────────┼───────────┐
        │           │           │
      engine      config      schema
        │           │
    ┌───┼───┐       │
    │   │   │       │
pipeline session  context
    │           │
    ├───────────┤
    │           │
component/   dict/
    │           │
    ├── processor   ├── trie
    ├── segmentor   └── table
    ├── translator
    ├── ascii_composer
    ├── key_binder
    ├── pinyin_segmentor
    └── pinyin_translator
```

Standalone modules (no internal dependencies):
- `key.rs`
- `candidate.rs`
- `schema.rs`

---

## Data Flow

```
KeyEvent
   │
   ▼
┌─────────────────────────────┐
│  Processor chain            │  Handle special keys (toggle, select, clear)
│  (first consumer wins)      │  Returns: Accepted / PassThrough / Commit / Clear
└──────────┬──────────────────┘
           │ (PassThrough → ASCII character)
           ▼
┌─────────────────────────────┐
│  Append to composing buffer │  session.composing += char (lowercased)
│  Update Session state       │
└──────────┬──────────────────┘
           ▼
┌─────────────────────────────┐
│  Segmentor chain            │  Split composing into segments
│  "nihao" → ["ni", "hao"]   │  Returns: Vec<Segment>
└──────────┬──────────────────┘
           ▼
┌─────────────────────────────┐
│  Translator chain           │  Look up each segment in dictionaries
│  segment → [candidates...]  │  Returns: Vec<Candidate>
└──────────┬──────────────────┘
           ▼
┌─────────────────────────────┐
│  Sort & rank candidates     │  By quality descending, user entries first
└──────────┬──────────────────┘
           ▼
    EngineOutput::Composing
    EngineOutput::Committed { text }
    EngineOutput::Passthrough
```

---

## Key Types

### Engine

The main entry point. Owns a `ConfigLoader`, a `Session`, and a `Pipeline`.

```rust
pub struct Engine {
    config_loader: ConfigLoader,
    active_schema_id: String,
    session: Session,
    pipeline: Pipeline,
}
```

### Session

Mutable state for the current composing session.

```rust
pub struct Session {
    pub composing: String,      // Current composing buffer
    pub cursor: usize,          // Cursor position
    pub candidates: Vec<Candidate>,  // Current candidate list
    pub selected: usize,        // Selected candidate index
    pub page_size: usize,       // Candidates per page (default: 5)
    pub page: usize,            // Current page
    pub history: Vec<CommitEntry>,  // Commit history
}
```

### Pipeline

Chain of trait-object components run in order.

```rust
pub struct Pipeline {
    pub processors: Vec<Box<dyn Processor>>,
    pub segmentors: Vec<Box<dyn Segmentor>>,
    pub translators: Vec<Box<dyn Translator>>,
}
```

### EngineOutput

```rust
pub enum EngineOutput {
    Composing(SessionStatus),   // Still composing
    Committed { text: String }, // Text committed
    Passthrough,                // Key not handled
}
```

---

## Configuration System

### Directory layout

```
~/.config/wim/
├── default.toml              # Global config (default_schema)
└── schemas/
    └── <schema_id>/
        ├── schema.toml       # Scheme definition
        └── *.dict.toml       # Dictionary files
```

### Schema TOML format

```toml
[meta]
schema_id = "pinyin"
name = "Pinyin"
version = "0.1.0"

[engine]
processors = ["ascii_composer", "key_binder"]
segmentors = ["pinyin_segmentor"]
translators = ["pinyin_translator"]

[switches]
ascii_mode = { options = ["Chinese", "Latin"], reset = 0 }

[translator.pinyin_translator]
dict = "pinyin.dict.toml"
initial_quality = 1.0
```

---

## Component System

Three trait hierarchies compose the processing pipeline:

| Trait | Method | Purpose |
|-------|--------|---------|
| `Component` | `name() -> &str` | Base trait, requires `Debug + Send + Sync` |
| `Processor` | `process(ctx, key, session) -> ProcessResult` | Handle keys, mutate session |
| `Segmentor` | `segment(ctx, session) -> Vec<Segment>` | Split composing into segments |
| `Translator` | `translate(ctx, segment) -> Vec<Candidate>` | Look up candidates for a segment |

### Built-in Components

| Component | Type | Description |
|-----------|------|-------------|
| `AsciiComposer` | Processor | F1 toggles Chinese/English mode; ASCII mode immediately commits printable chars |
| `KeyBinder` | Processor | Space (select/commit), BackSpace (pop char), Enter (commit), Escape (clear), Number (select candidate) |
| `PinyinSegmentor` | Segmentor | Greedy longest-match syllable segmentation using ~410 valid pinyin syllables |
| `PinyinTranslator` | Translator | Looks up segment text in a TrieDict, merges user dict entries with quality boost |

### ProcessResult

```rust
pub enum ProcessResult {
    Accepted,           // Key consumed, continue processing
    PassThrough,        // Key not handled, pass to next processor
    Commit(String),     // Commit text immediately
    Clear,              // Clear composing state
}
```

---

## Dictionary System

| Type | Description | Status |
|------|-------------|--------|
| `TrieDict` | Prefix-tree (trie) dictionary, ideal for pinyin | Implemented |
| `TableDict` | Exact-match table dictionary, ideal for wubi | Stub (no-op) |

### TrieDict

- **Lookup**: O(n) exact match by code
- **Prefix search**: O(n) all entries under a prefix
- **Load formats**: TOML (`[[entry]]`) and TSV (`code\ttext\tweight`)
- **Save**: TSV format
- **Learn**: Inserts entries with weight 0.5, marked as user entries

### Dictionary Trait

```rust
pub trait Dictionary: Debug + Send + Sync {
    fn lookup(&self, code: &str) -> Vec<DictEntry>;
    fn reverse_lookup(&self, text: &str) -> Vec<String>;
    fn learn(&mut self, entry: &CommitEntry);
    fn save(&self, path: &Path) -> Result<()>;
}
```

---

## Error Handling

```rust
pub type Result<T> = std::result::Result<T, Error>;

pub enum Error {
    Config(String),         // Configuration error
    Io(std::io::Error),     // I/O error
    TomlParse(de::Error),   // TOML parsing error
    UnknownSchema(String),  // Schema not found
    Dict(String),           // Dictionary error
}
```

---

## Testing

The project has extensive unit tests (~2135 lines of tests vs ~1478 lines of implementation).

Run tests:
```bash
cargo test
```

---

## Roadmap

| Phase | Focus | Status |
|-------|-------|--------|
| Phase 0 | Framework: workspace, config, Engine/Session skeleton, traits, CLI | ✅ Done |
| Phase 1 | Basic components + Pinyin: AsciiComposer, KeyBinder, PinyinSegmentor, PinyinTranslator, TrieDict | ✅ Done |
| Phase 2 | C API + Linux integration | ❌ Not started |
| Phase 3 | Advanced: Rime compat, schema switching, reverse lookup, fuzzy sound, custom phrases | ❌ Planned |
| Future | Scripting, dynamic plugins, cross-platform | ❌ Planned |

---

## Development

### Prerequisites

- Rust toolchain (edition 2024)
- Nix (optional, for reproducible dev environment)

### Quick start

```bash
# Run tests
cargo test

# Run CLI
cargo run -p wim-cli -- ./wim-config

# Build
cargo build
```
