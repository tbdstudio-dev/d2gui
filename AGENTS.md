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

## Canvas Undo / Redo

- Keep history action-based even when a reversible action takes more space
  than a snapshot. Memory savings are secondary.
- Keep `CanvasAction` as the editing entry point. Push one reversible history
  entry per committed edit, including any related changes. Group previews
  into one entry on Save and discard them on Cancel.
- Apply entries backward for Undo and forward for Redo. A new edit after
  Undo discards the redo branch.
- Reuse existing data types. Store complete affected objects or settings
  when convenient. Reserve full document capture for initializing the base
  and importing a document.
- Use Shape IDs in history. Keep ECS `Entity` handles out of committed entries.
  Identical editable arrows are interchangeable. Match full `ArrowData` and
  change one occurrence at a time, preserving inherited arrows.
- Test Undo and Redo together, including side effects on related objects,
  D2 source, and boards when applicable.
