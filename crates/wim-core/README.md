# wim-core

Engine core library for Water IME.

This crate implements the IME processing pipeline: config loading, schema management, key event processing, input segmentation, dictionary lookup, and candidate ranking.

## Modules

| Module | Description |
|--------|-------------|
| `engine` | Main `Engine` orchestrator — `process_key()`, `activate_schema()`, pipeline construction |
| `session` | `Session` state — composing buffer, cursor, candidates, commit history |
| `pipeline` | `Pipeline` — ordered chains of processors, segmentors, and translators |
| `config` | `ConfigLoader` — loads `default.toml` and scans schema directories |
| `schema` | `Schema` — TOML deserialization of input scheme definitions |
| `key` | `KeyEvent`, `KeyCode`, `Modifiers` — keyboard event representation |
| `candidate` | `Candidate`, `Segment`, sorting utilities |
| `context` | `Context` — schema + schema_dir passed to components |
| `component` | Component system — `Component`, `Processor`, `Segmentor`, `Translator` traits and built-in implementations |
| `dict` | Dictionary system — `Dictionary` trait, `TrieDict`, `TableDict` |

## Component Implementations

| Component | Type | Description |
|-----------|------|-------------|
| `AsciiComposer` | Processor | F1 toggles Chinese/English mode; commits printable chars in ASCII mode |
| `KeyBinder` | Processor | Space/Enter/Backspace/Escape/Number key handling |
| `PinyinSegmentor` | Segmentor | Greedy longest-match pinyin syllable segmentation |
| `PinyinTranslator` | Translator | Pinyin → candidate lookup via TrieDict with user dict boost |

## Testing

```bash
cargo test -p wim-core
```
