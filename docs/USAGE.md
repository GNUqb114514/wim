# Water IME — User Guide

## What is Water IME?

Water IME is a Rust input method engine library. It provides a cross-platform
IME engine with a pipeline architecture — input schemes are fully configurable
via TOML files, and frontends communicate through a simple `process_key()`
interface.

Currently in **Phase 1**: the framework, Pinyin input scheme, and CLI test tool
are functional.

---

## Quick Start

```bash
# Build all crates
cargo build

# Run tests
cargo test

# Run the interactive CLI with the example config
cargo run -p wim-cli -- ./wim-config
```

Example CLI session:

```
Water IME CLI (config: ./wim-config)
Type .help for help
ni
composing: ni  [ ▶你◀ 尼 妮 拟 ]
hao
composing: nihao  [ ▶你好◀ ]
1
▶ 你好
```

---

## CLI Usage (`wim-cli`)

### Running

```bash
cargo run -p wim-cli [config-directory]
```

If no config directory is given, defaults to `~/.config/wim/`.

### Interactive Commands

| Input | Action |
|-------|--------|
| `a`–`z` | Appends to the composing buffer (pinyin input). Uppercase is lowercased. |
| `<space>` | Selects the highlighted candidate, or commits composing text as-is |
| `<backspace>` | Deletes the last character from the composing buffer |
| `<enter>` | Commits composing text as-is |
| `<number>` (1–9) | Selects a candidate by 1-based index |
| `.quit` / `.q` | Exit the CLI |
| `.help` | Print help message |
| `.ascii` | Toggle ASCII mode (emulates F1 — switches between Chinese and echo schema) |
| *(empty line)* | Commits composing text (sends Enter) |

---

## Config Directory Layout

Configuration files live under a config directory (default `~/.config/wim/`):

```
~/.config/wim/
├── default.toml                     # Global config
└── schemas/<schema_id>/
    ├── schema.toml                  # Schema definition
    └── <dict_file>.toml             # Dictionary data
```

### `default.toml` Reference

| Field | Type | Description |
|-------|------|-------------|
| `default_schema` | Optional string | Schema ID to activate by default (e.g. `"pinyin"`) |
| `toggle_key` | Optional string | Key to toggle between default and echo schema. Default: `"F1"` |
| `schema_list` | Optional array | Explicit list of schemas (alternative to directory scanning) |

**`toggle_key` recognized values:**

- Function keys: `F1`–`F24`
- Named keys: `Shift`, `Control`/`Ctrl`, `Alt`, `Super`, `Enter`, `Escape`/`Esc`,
  `BackSpace`/`Backspace`, `Tab`, `Space`, `Left`, `Right`, `Up`, `Down`,
  `PageUp`/`PageDown`, `Home`, `End`, `Delete`
- Numpad: `Number0`–`Number9`
- Single printable character: `"a"`, `","`, `"1"`, etc.
- Raw scancode as decimal number (32–255)

Example:

```toml
default_schema = "pinyin"
toggle_key = "F2"
```

---

## Schema Format

A schema file at `schemas/<id>/schema.toml` defines an input method scheme:

```toml
[meta]
schema_id = "pinyin"           # Unique ID (must match directory name)
name = "拼音输入"               # Human-readable display name
version = "0.1.0"               # Optional version string

[engine]
processors = ["ascii_composer", "key_binder"]
segmentors = ["pinyin_segmentor"]
translators = ["pinyin_translator"]

[switches]
ascii_mode = { options = ["中文", "西文"], reset = 0 }

[translator.pinyin_translator]
dict = "pinyin.dict.toml"
initial_quality = 1.0
```

### Registered Components

**Processors** (first-wins — first to return non-Passthrough wins):

| Name | Description |
|------|-------------|
| `ascii_composer` | Toggle Chinese/English mode within the schema. In ASCII mode, printable chars are committed immediately. |
| `echo` | Commits all printable ASCII directly (used by the built-in echo schema). |
| `key_binder` | Handles Space (select/commit), BackSpace (pop char), Enter (commit), Escape (clear), Number 1-9 (select candidate). |

**Segmentors** (all results aggregated):

| Name | Description |
|------|-------------|
| `pinyin_segmentor` | Greedy longest-match pinyin syllable segmentation (~410 valid syllables, max 6 chars per syllable). |

**Translators** (all results aggregated):

| Name | Description |
|------|-------------|
| `pinyin_translator` | Looks up segment text in a TrieDict dictionary. Configurable via `[translator.pinyin_translator]`. |

---

## Dictionary Format

Dictionaries use TOML `[[entry]]` format (TSV format is also supported):

```toml
[[entry]]
code = "ni"
text = "你"
weight = 100.0

[[entry]]
code = "ni"
text = "尼"
weight = 80.0

[[entry]]
code = "hao"
text = "好"
weight = 100.0
```

### TSV Format

Fields are tab-separated (`code<tab>text<tab>weight`). Lines starting with `#`
are comments.

```
ni	你	100.0
ni	尼	80.0
```

### Candidate Sorting

Candidates are sorted by:
1. Quality (higher weight first)
2. User entries first at equal quality

When a candidate is committed, the translator records it in an in-memory user
dictionary with weight 0.5 and a +1.0 quality boost.

---

## Creating a Custom Schema

1. Create a directory under `schemas/` named with your schema ID:

```
~/.config/wim/schemas/my_schema/schema.toml
```

2. Write your `schema.toml` with the desired components.

3. Create a dictionary file referenced by your translator config.

4. Set `default_schema = "my_schema"` in `default.toml`.

5. Run the CLI to test:

```bash
cargo run -p wim-cli
```

---

## Architecture Overview

```
KeyEvent
   │
   ├─ Engine toggle check (F1 switches between schemas)
   │
   ├─ Processor chain (first-wins)
   │   ├─ AsciiComposer
   │   └─ KeyBinder
   │
   ├─ If PassThrough and event.text is ASCII letter:
   │   └─ Lowercased char appended to composing buffer
   │
   ├─ Segmentor chain (all results aggregated)
   │   └─ PinyinSegmentor
   │
   ├─ Translator chain (all results aggregated)
   │   └─ PinyinTranslator (TrieDict lookup)
   │
   ├─ sort_candidates()
   │
   └─ EngineOutput: Composing / Committed / Passthrough
```

### Built-in Echo Schema

The engine always includes a built-in echo schema (`builtin_echo`) that
immediately commits any printable ASCII character. This serves as the fallback
when no user schemas exist, and is the "English mode" that the toggle key
switches to.

---

## Project Layout

```
crates/
├── wim-core/      # Engine library (pipeline, components, config, dict)
├── wim-sys/       # C API stub (not yet implemented)
└── wim-cli/       # Interactive CLI test harness
```

See [DESIGN.md](DESIGN.md) for architecture rationale and [STRUCTURE.md](STRUCTURE.md)
for detailed module layout.
