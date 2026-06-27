# wim-config

Default user configuration directory for Water IME.

This directory mirrors the expected layout of `~/.config/wim/` and serves as both documentation and a ready-to-use configuration for the Pinyin input scheme.

## Layout

```
wim-config/
├── default.toml               # Global defaults (default_schema = "pinyin")
└── schemas/pinyin/
    ├── schema.toml            # Pinyin input scheme definition
    └── pinyin.dict.toml       # Pinyin dictionary (120 entries, 18 codes)
```

## Schema Format

See the [Design Document](../docs/DESIGN.md) for the full schema TOML reference.
