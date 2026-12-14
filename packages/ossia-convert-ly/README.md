# ossia-convert-ly

`migrate(&str)` upgrades a single UTF-8 LilyPond source from 2.14.0 through
2.26.0 to `TARGET` (2.26.0). The library runs entirely in memory. It does
not follow includes, execute Scheme or invoke LilyPond. Use
`migrate_with_cancel` to check for cancellation between version steps.

The source must contain a top-level three-part declaration such as
`\version "2.14.2"`. All declarations must agree. The version check ignores
comments and strings. As in the upstream converter, individual rules can
rewrite text inside comments and strings. Output uses LF line endings.

- Invalid declarations, unsupported versions and cancellation return `Err`.
- Check `Migration.failure` before using `Migration.source`. When a rule
  stops, the source contains only completed steps and is for diagnosis.
- Review `Migration.warnings` before accepting the candidate. The engine
  handles confirmation and preserves the original input.

## Maintaining the rules

Keep each version step in the same order as LilyPond's
[conversion rules](https://gitlab.com/lilypond/lilypond/-/blob/v2.26.0/python/convertrules.py).
See [NOTICE](NOTICE) for attribution. Add one matching line to
[the fixtures](tests/fixtures/rules.txt) with a snippet that exercises the
step. Use the version alone for a pass-through step. The tests check the
catalog and run each snippet from both sides of the version boundary.

## Testing

Run from the workspace root. The default tests need only Rust.

```sh
cargo test -p ossia-convert-ly
```

For differential and rendering tests, point the variable at the installed
distribution for your platform.

```sh
export OSSIA_TEST_LILYPOND_ROOT="$PWD/vendor/lilypond/2.26.0-darwin-arm64"
cargo test -p ossia-convert-ly --test differential official_rules -- --ignored --nocapture
cargo test -p ossia-engine --test native_engine native_convert_ly -- --ignored
```

To compare a local directory of historical UTF-8 `.ly` files in the supported
version range, run the following in the same shell.

```sh
OSSIA_TEST_CONVERT_LY_CORPUS=/absolute/path/to/scores \
  cargo test -p ossia-convert-ly --test differential historical_scores -- --ignored --nocapture
```

The test runs the bundled `convert-ly --edit --current-version` on temporary
copies and compares the source after newline normalization, whether conversion
stopped, whether successful conversions raised warnings, and the batch exit
status. Diagnostic wording can differ. Files with invalid declarations are
reported separately and checked for rejection by Ossia.
