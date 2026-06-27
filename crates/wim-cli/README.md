# wim-cli

Interactive CLI test harness for the Water IME engine.

Reads input line-by-line from stdin, parses characters as `KeyEvent`s, feeds them to the `Engine`, and displays composing status and candidates.

## Usage

```bash
cargo run -p wim-cli [config-directory]
```

Default config directory: `~/.config/wim`

## Commands

| Input | Action |
|-------|--------|
| `<letter>` | Input pinyin (appends to composing buffer) |
| `<space>` | Select candidate / commit composing text |
| `<backspace>` | Delete last character from composing buffer |
| `<enter>` | Commit composing text |
| `<number>` (1-9) | Select candidate by index |
| `.quit` / `.q` | Exit |
| `.help` | Show help |
| `.ascii` | Toggle ASCII mode (emulates F1 key) |

## Example

```
$ cargo run -p wim-cli -- ./wim-config
Water IME CLI (config: ./wim-config)
Type .help for help
ni
composing: ni  [ ▶你◀ 尼 妮 拟 ]
hao
composing: nihao  [ ▶你好◀ ]
1
▶ 你好
```
