# wim-sys

C API bindings for the Water IME engine.

This crate will expose `wim-core` functionality through a stable C API suitable for integration with input method frameworks such as fcitx5 and ibus.

## Status

**Stub** — No actual C exports yet. This crate exists as a placeholder for Phase 2 development.

## Planned API

```c
wim_engine_t* wim_engine_new(const char* config_dir);
void          wim_engine_free(wim_engine_t* engine);
wim_output_t  wim_process_key(wim_engine_t* engine, uint32_t keycode, uint32_t modifiers);
wim_status_t  wim_get_status(const wim_engine_t* engine);
void          wim_select_candidate(wim_engine_t* engine, size_t index);
```
