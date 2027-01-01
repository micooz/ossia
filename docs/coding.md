# Coding conventions

## Basic rules

- Fail fast with explicit errors; do not add fallback logic unless requested.
  Let errors propagate without handling them inside the business layer.
- Preserve existing changes. Do not revert staged files or check out, commit
  from, clean, or delete another session's worktree or logs.

## Structure and reuse

- Reuse existing utilities in the owning module. Put reusable general-purpose
  functions there when extraction is warranted.
- Call the owning module or service directly and keep simple one-use logic
  inline. Extract helpers or add abstractions to hide meaningful complexity,
  maintain a real boundary, or reuse logic. Avoid broad wrappers that only pass
  values through layers.
- Keep source files under 500 lines where practical by splitting them into
  focused modules. Unit test files are exempt.

## Types and documentation

- Use types from the owning library or module. Do not duplicate them locally or
  assert values as substitute types to work around TypeScript errors.
- Let TypeScript infer return types unless inference is incorrect or an explicit
  annotation is needed to preserve a public contract.
- Document externally exposed types, interfaces, functions, and classes. Add
  functional comments to key logic branches.

## Tests

- For a bug or issue, first reproduce it with a failing test, then verify the
  fix.
- Organize module tests to mirror the source directory structure; each unit
  test file tests its corresponding source file. Place Rust tests under the
  crate's `tests/` and front-end tests under the owning package’s `tests/`.
- Include unit tests that need private internals from the owning module with
  `#[cfg(test)]` and `#[path = "..."]`. Keep production visibility unchanged.
  If Cargo would discover these files as integration tests, disable `autotests`
  and explicitly declare the integration test targets in the crate's manifest.
- Verify styles through component behavior and the toolchain. Do not test
  stylesheets or source files with regular-expression assertions.

## Platform compatibility

- Target macOS 15 on Apple Silicon, macOS 12 on Intel and Windows 10
  version 1809 (build 17763) on x64, including Windows 11. Keep Windows
  10 version 1803 working where practical. Avoid version checks that
  block installation on older Windows builds.
- Check native API availability and dependency minimums when upgrading
  Rust, Tauri, LilyPond or inference libraries. Keep optional GPU libraries
  out of startup imports. Probe required entry points before using an
  accelerator and keep CPU inference available when they are missing.
- Use the system WebKit on macOS and WebView2 on Windows for management.
  Score pages target current Chrome, Edge, Firefox and Safari. Internet
  Explorer and EdgeHTML are outside the browser support matrix.

### WebKit compatibility

- The desktop UI must work with the system WebKit on macOS 12. Keep fallbacks
  for unsupported CSS features in `packages/desktop/src/legacy-webkit.css`, shared
  by the management, library and score entries. When adding `color-mix()`,
  container queries or subgrid, provide and verify a fallback there. Test
  light and dark themes when a fallback depends on theme colors.
