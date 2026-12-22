# CHRONO-JIFF-PILOT: TT2 tier-1 dual-run on clock-kit

Date: 2026-12-22. Lane TT2. Source inventory:
`engineering-standards/docs/CHRONO-INVENTORY.md`.

## Verdict

clock-kit carries **zero direct chrono usage**: 0 types, 0 functions,
0 format strings. `chrono` is absent from its dependency graph; the
`chronoshift` bridge is the only chrono-adjacent surface and clock-kit
consumes it with `default-features = false`, so chrono never arrives.
The inventory doc's linchpin named `clock` (the chronoshift wrapper,
package `chronoshift`), not clock-kit; clock-kit is its L1 precision
sibling. The jiff pilot here is therefore additive interop plus a
differential harness, not a replacement of a chrono path.

## Inventory (every chrono-related site)

| file:line | item | kind |
|---|---|---|
| Cargo.toml:28,38 | `chronoshift` optional feature/dep (`default-features = false`) | dependency edge |
| src/clock.rs:38 | `impl<T: chronoshift::Clock> Clock for T` | bridge impl |
| src/clock.rs:40 | `chronoshift::Clock::now_ns(self) -> i64` | timestamp (epoch nanos) |
| src/clock.rs:45 | `u64::try_from(ns).unwrap_or(0)` | timestamp clamp |
| src/timestamp.rs:22 | `WallTime(u64)` epoch nanos | timestamp |
| src/timestamp.rs:98 | `Timestamp { wall, mono }` | timestamp |
| tests/chronoshift_bridge.rs:22 | bridged mock clock test | test |

Classification: date-only 0; timestamp 4 (all epoch-nanos); timezone-aware
0 (no chrono-tz, no `Local`, no `DateTime<Local>`); parsing/formatting 0
(clock-kit has no string date surface).

## What was built (strangler phases 0 to 2)

- Feature `jiff` (`jiff = ["dep:jiff", "jiff/std", "std"]`), non-default:
  `WallTime::to_jiff() -> jiff::Timestamp` and
  `WallTime::from_jiff(jiff::Timestamp) -> WallTime` (src/timestamp.rs:74,82).
  `from_jiff` clamps pre-epoch to 0 (matching the chronoshift bridge and
  `WallTime::system()`) and saturates beyond `u64` to `u64::MAX`.
- `chrono = "0.4"` as a **dev-dependency only** (Cargo.toml:59): the
  reference side of the dual run. It never enters the public graph.
- tests/chrono_jiff_differential.rs: one deterministic corpus (18 named
  edges plus a 128-value seeded xorshift sweep = 146 instants) covering
  epoch edges, leap day 2024-02-29, month ends, a non-leap century edge
  (2100-03-01), DST transition instants as plain timestamps (clock-kit has
  no tz types, so no zone conversion is exercised), `i64::MAX`,
  `i64::MAX+1`, and `u64::MAX`.

## Differential result

**Value mismatches: 0.** All six checks pass over all 146 instants:
civil fields (year..nanosecond) from each library's calendar math,
hand-built canonical RFC3339 bytes, fixed 9-digit strftime bytes, native
RFC3339 cross-parse in both directions, `WallTime` round trip plus both
clamps, and the i64 bridge shape.

Classified deltas (not value mismatches; recorded, not hidden):

1. **Formatting policy (semantic difference, neither wrong).** Native
   `Display` differs: chrono `SecondsFormat::AutoSi` groups the fraction
   to 3/6/9 digits, jiff trims trailing zeros (`.120` vs `.12`). The test
   proves every delta is trailing-zero padding only and that both sides
   parse to the same instant.
2. **Range gap (jiff correct; chrono path range-limited).** Above
   `i64::MAX` epoch nanos (2262-04-11) the i64 chrono bridge shape cannot
   represent the instant and clamps to 0, while jiff and `WallTime`
   (u64) represent up to `u64::MAX` (2554-07-21). This is a property of
   chronoshift's `i64` interface, not of clock-kit.
3. **Formatter dialect (documented).** chrono `%.9f` emits the decimal
   point with the fraction; jiff `%9f` emits fraction digits only, the
   dot is literal.

## Gates

`cargo test` (default) PASS; `cargo test --features jiff` PASS (6/6
differential); `cargo clippy --all-targets --all-features -- -D warnings`
PASS; `cargo fmt --check` PASS. `CARGO_TARGET_DIR` was
`$HOME/.cache/cargo-target-tt2`.

## Switch recommendation

No default flip in clock-kit: there is no chrono path to flip, and the
`jiff` interop should stay opt-in until consumers ask for it. The
evidence supports GO for the next lane on the actual linchpin, the
`clock` repo (chronoshift): add `now_jiff()` beside `now_chrono()`,
dual-run them, switch reads, keep chrono behind its feature for one
release, then delete `now_chrono()` and the chrono feature. The
differential harness here is reusable for that lane.
