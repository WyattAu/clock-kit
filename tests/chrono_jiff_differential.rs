//! TT2 dual-run differential: chrono (reference) vs jiff (candidate).
//!
//! clock-kit carries no chrono types of its own; the only chrono-derived
//! surface is the epoch-nanos wall scale (`WallTime`, and the i64 nanos the
//! chronoshift bridge feeds it). This harness runs one deterministic corpus
//! through both libraries and through clock-kit's jiff conversions.
//!
//! clock-kit has no timezone-aware types, so DST boundaries appear only as
//! plain instants; no zone conversion is exercised.

#![cfg(feature = "jiff")]
#![forbid(unsafe_code)]

use chrono::{DateTime, Datelike, SecondsFormat, Timelike, Utc};
use clock_kit::WallTime;
use jiff::tz::TimeZone;
use jiff::Timestamp as JiffTimestamp;

/// Fixed corpus: named edges (epoch, leap day, month ends, DST instants,
/// the i64 and u64 edges) plus a seeded xorshift sweep. Deterministic by
/// construction: same inputs on every run, no RNG.
fn corpus() -> Vec<(&'static str, u64)> {
    let mut out: Vec<(&'static str, u64)> = vec![
        ("epoch", 0),
        ("epoch+1ns", 1),
        ("epoch+1us", 1_000),
        ("epoch+1ms", 1_000_000),
        ("epoch+1s", 1_000_000_000),
        ("epoch-1ns-as-u64", 999_999_999),
        ("2023-01-31T23:59:59.999999999Z", 1_675_209_599_999_999_999),
        ("2023-04-30T23:59:59.999999999Z", 1_682_899_199_999_999_999),
        ("2024-02-29T23:59:59.999999999Z", 1_709_251_199_999_999_999),
        ("2024-12-31T23:59:59.999999999Z", 1_735_689_599_999_999_999),
        ("2100-03-01T00:00:00Z", 4_107_542_400_000_000_000),
        // DST transition instants, plain timestamps only (no tz types here).
        ("us-spring-forward-2024", 1_710_054_000_000_000_000),
        ("us-fall-back-2024", 1_730_613_600_000_000_000),
        ("eu-spring-forward-2024", 1_711_846_800_000_000_000),
        ("mixed-nanos", 1_234_567_890_123_456_789),
        ("i64-max", 9_223_372_036_854_775_807),
        ("i64-max+1", 9_223_372_036_854_775_808),
        ("u64-max", 18_446_744_073_709_551_615),
    ];
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    for _ in 0..128 {
        state = xorshift(state);
        out.push(("sweep", state));
    }
    out
}

fn xorshift(mut x: u64) -> u64 {
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    x
}

/// chrono reference path: u64 epoch nanos through `DateTime::from_timestamp`.
fn chrono_at(n: u64) -> DateTime<Utc> {
    let secs = i64::try_from(n / 1_000_000_000).unwrap_or(i64::MAX);
    let nanos = u32::try_from(n % 1_000_000_000).unwrap_or(0);
    DateTime::from_timestamp(secs, nanos).unwrap_or(DateTime::<Utc>::UNIX_EPOCH)
}

/// jiff candidate path: the same instant as `jiff::Timestamp`.
fn jiff_at(n: u64) -> JiffTimestamp {
    JiffTimestamp::from_nanosecond(i128::from(n)).unwrap_or(JiffTimestamp::UNIX_EPOCH)
}

/// Every civil field, from each library's own calendar math.
#[test]
fn civil_fields_agree_over_corpus() {
    for (label, n) in corpus() {
        let c = chrono_at(n);
        let jd = TimeZone::UTC.to_datetime(jiff_at(n));
        assert_eq!(
            i64::from(jd.year()),
            i64::from(c.year()),
            "year {label} n={n}"
        );
        assert_eq!(
            i64::from(jd.month()),
            i64::from(c.month()),
            "month {label} n={n}"
        );
        assert_eq!(i64::from(jd.day()), i64::from(c.day()), "day {label} n={n}");
        assert_eq!(
            i64::from(jd.hour()),
            i64::from(c.hour()),
            "hour {label} n={n}"
        );
        assert_eq!(
            i64::from(jd.minute()),
            i64::from(c.minute()),
            "minute {label} n={n}"
        );
        assert_eq!(
            i64::from(jd.second()),
            i64::from(c.second()),
            "second {label} n={n}"
        );
        assert_eq!(
            i64::from(jd.subsec_nanosecond()),
            i64::from(c.nanosecond()),
            "nanos {label} n={n}"
        );
    }
}

fn canon(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64, ns: i64) -> String {
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{ns:09}Z")
}

/// Byte-identical canonical RFC3339, built from each library's civil
/// fields (no formatter dialect in the way).
#[test]
fn canonical_rfc3339_bytes_identical() {
    for (label, n) in corpus() {
        let c = chrono_at(n);
        let jd = TimeZone::UTC.to_datetime(jiff_at(n));
        let cs = canon(
            i64::from(c.year()),
            i64::from(c.month()),
            i64::from(c.day()),
            i64::from(c.hour()),
            i64::from(c.minute()),
            i64::from(c.second()),
            i64::from(c.nanosecond()),
        );
        let js = canon(
            i64::from(jd.year()),
            i64::from(jd.month()),
            i64::from(jd.day()),
            i64::from(jd.hour()),
            i64::from(jd.minute()),
            i64::from(jd.second()),
            i64::from(jd.subsec_nanosecond()),
        );
        assert_eq!(cs, js, "{label} n={n}");
    }
}

/// Byte-identical fixed 9-digit formatting through each library's own
/// strftime engine (chrono `%.9f` vs jiff `%9f`).
#[test]
fn fixed_precision_strftime_bytes_identical() {
    for (label, n) in corpus() {
        let cs = chrono_at(n).format("%Y-%m-%dT%H:%M:%S%.9fZ").to_string();
        // jiff's %f emits the fraction digits only; the dot is literal.
        let js = jiff_at(n).strftime("%Y-%m-%dT%H:%M:%S.%9fZ").to_string();
        assert_eq!(cs, js, "{label} n={n}");
    }
}

/// Native RFC3339 output: cross-parse must always agree on the instant.
/// Byte deltas are allowed only as fraction padding (chrono groups to
/// 3/6/9 digits, jiff trims trailing zeros); anything else is a failure.
#[test]
fn native_rfc3339_cross_parses_and_deltas_are_trailing_zeros_only() {
    for (label, n) in corpus() {
        let chrono_s = chrono_at(n).to_rfc3339_opts(SecondsFormat::AutoSi, true);
        let jiff_s = jiff_at(n).to_string();

        // chrono -> jiff
        let jp: JiffTimestamp = chrono_s.parse().unwrap_or(JiffTimestamp::UNIX_EPOCH);
        assert_eq!(
            jp.as_nanosecond(),
            i128::from(n),
            "jiff parse of chrono {label} n={n}"
        );

        // jiff -> chrono
        let cp = chrono::DateTime::parse_from_rfc3339(&jiff_s)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or(DateTime::<Utc>::UNIX_EPOCH);
        assert_eq!(
            cp.timestamp(),
            i64::try_from(n / 1_000_000_000).unwrap_or(i64::MAX),
            "chrono parse of jiff secs {label} n={n}"
        );
        assert_eq!(
            u64::from(cp.timestamp_subsec_nanos()),
            n % 1_000_000_000,
            "chrono parse of jiff nanos {label} n={n}"
        );

        if chrono_s != jiff_s {
            let (cp_prefix, cp_frac) = split_fraction(&chrono_s);
            let (jp_prefix, jp_frac) = split_fraction(&jiff_s);
            assert_eq!(cp_prefix, jp_prefix, "non-fraction delta {label} n={n}");
            assert_eq!(
                cp_frac.trim_end_matches('0'),
                jp_frac.trim_end_matches('0'),
                "fraction delta is not trailing zeros {label} n={n}: {chrono_s} vs {jiff_s}"
            );
        }
    }
}

/// Split `prefix[.fraction]Z` into (prefix, fraction); no string indexing.
fn split_fraction(s: &str) -> (&str, &str) {
    let no_z = s.strip_suffix('Z').unwrap_or(s);
    match no_z.split_once('.') {
        Some((prefix, frac)) => (prefix, frac),
        None => (no_z, ""),
    }
}

/// clock-kit's jiff conversions: exact round trip over the whole u64
/// corpus, plus the documented clamps at both edges.
#[test]
fn walltime_jiff_round_trip_and_clamps() {
    for (label, n) in corpus() {
        let w = WallTime::from_unix_nanos(n);
        let j = w.to_jiff();
        assert_eq!(j.as_nanosecond(), i128::from(n), "{label} n={n}");
        assert_eq!(WallTime::from_jiff(j), w, "{label} n={n}");
    }

    // Pre-epoch clamps to zero, mirroring the chronoshift bridge and
    // WallTime::system().
    let before_epoch = JiffTimestamp::from_nanosecond(-1).unwrap_or(JiffTimestamp::UNIX_EPOCH);
    assert_eq!(WallTime::from_jiff(before_epoch), WallTime::UNIX_EPOCH);

    // Beyond u64 saturates instead of wrapping.
    let beyond = JiffTimestamp::from_nanosecond(i128::from(u64::MAX) + 1)
        .unwrap_or(JiffTimestamp::UNIX_EPOCH);
    assert_eq!(WallTime::from_jiff(beyond).unix_nanos(), u64::MAX);
}

/// The existing chrono/i64 bridge shape (`i64` nanos, negatives clamp to
/// 0) against the jiff path. Within i64 they must agree exactly; above
/// i64::MAX the chrono path cannot represent the instant while jiff can,
/// which is the one classified range gap of the pilot.
#[test]
fn chrono_i64_bridge_matches_jiff_within_range() {
    let i64_max = u64::try_from(i64::MAX).unwrap_or(u64::MAX);
    for (label, n) in corpus() {
        let j = jiff_at(n);
        match i64::try_from(n) {
            Ok(n64) => {
                // The chronoshift bridge shape: signed nanos, clamp negatives.
                let chrono_path = WallTime::from_unix_nanos(u64::try_from(n64).unwrap_or(0));
                assert_eq!(WallTime::from_jiff(j), chrono_path, "{label} n={n}");
            }
            Err(_) => {
                assert!(n > i64_max, "{label} n={n}");
                // jiff keeps the instant; the i64 chrono path would clamp to 0.
                assert_eq!(WallTime::from_jiff(j).unix_nanos(), n);
                assert_eq!(
                    WallTime::from_unix_nanos(
                        u64::try_from(i64::try_from(n).unwrap_or(0)).unwrap_or(0)
                    ),
                    WallTime::UNIX_EPOCH
                );
            }
        }
    }
}
