## File Access Rules

Do not read, inspect, or modify the following files unless
explicitly requested by the user:

- Cargo.lock
- target/**
- dist/**
- assets/d2/**
- **/*.wasm
- **/*.bin
- **/*.ttf
- **/*.woff
- **/*.woff2
- THIRD_PARTY_LICENSES.txt

## Rust Development

- Modify Cargo.toml for dependency and version changes.
- Never manually edit Cargo.lock.
- Let Cargo manage Cargo.lock automatically.
- Prefer searching within src/ when inspecting code.
- Exclude generated files and binary assets from searches.
