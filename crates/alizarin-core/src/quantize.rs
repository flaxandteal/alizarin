// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ordered-value quantization: the shared encoding for `IndexClass::Ordered`.
//!
//! Lives here, not in the emitter, because BOTH sides need the SAME function:
//! the emitter quantizes a tile's value into the head's `value_tags` column, and
//! a query-builder quantizes the endpoints of a range filter into the same
//! integer space. If they disagreed by a day, a range query would silently miss
//! its own boundary. One function, one truth.
//!
//! The keys are SIGNED integers. SQLite's `INTEGER` is i64 and orders signed, so
//! a pre-1970 date is simply a negative day count that sorts before 1970 — no
//! bias needed. (v1 RM stored a u32 and added 2³¹ to keep the order under
//! unsigned comparison; the head's signed column makes that unnecessary.)

use serde::Serialize;

/// A date string (`YYYY`, `YYYY-MM`, or `YYYY-MM-DD`, optionally with a time
/// suffix that is ignored — day precision) → signed days since 1970-01-01.
///
/// `None` unless the whole date portion is `YYYY[-MM[-DD]]` with a real month
/// and day (so `"1850-01/1860"` or `"2004-06~"` is `None`, not the bare year:
/// for EDTF, use [`quantize_edtf`]). Missing month/day default to 1 (so
/// `"2020"` is 2020-01-01), matching how a bare year is a point at the start of
/// its range.
pub fn quantize_date(date_str: &str) -> Option<i64> {
    let (year, month, day) = date_parts(date_str)?;
    Some(days_from_civil(year, month.unwrap_or(1), day.unwrap_or(1)))
}

/// Like [`quantize_date`], but the LAST day the string covers, in the same
/// integer space: `"1860"` is 1860-12-31, `"1860-02"` is 1860-02-29. Use it for
/// the upper end of a range, where a bare year means "up to the end of it".
pub fn quantize_date_upper(date_str: &str) -> Option<i64> {
    let (year, month, day) = date_parts(date_str)?;
    let month = month.unwrap_or(12);
    let day = day.unwrap_or_else(|| days_in_month(year, month));
    Some(days_from_civil(year, month, day))
}

/// `YYYY[-MM[-DD]]` → (year, month, day), month and day `None` if absent. The
/// whole date portion must parse, with a month in 1-12 and a day in its month.
/// Ignores a time suffix (after `T` or a space) and allows a leading `-` for
/// years before 1 (year 0 is 1 BCE).
fn date_parts(date_str: &str) -> Option<(i64, Option<i64>, Option<i64>)> {
    let date_part = date_str.split(['T', ' ']).next().unwrap_or(date_str).trim();
    let (neg, rest) = match date_part.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, date_part),
    };
    let mut parts = rest.split('-');
    let year_abs = digits(parts.next()?)?;
    let year = if neg { -year_abs } else { year_abs };
    let month = match parts.next() {
        Some(month) => Some(digits(month)?),
        None => None,
    };
    let day = match parts.next() {
        Some(day) => Some(digits(day)?),
        None => None,
    };
    if parts.next().is_some() {
        return None;
    }
    if let Some(month) = month {
        if !(1..=12).contains(&month) {
            return None;
        }
        if day.is_some_and(|day| !(1..=days_in_month(year, month)).contains(&day)) {
            return None;
        }
    }
    Some((year, month, day))
}

/// An unsigned run of ASCII digits, or `None`.
fn digits(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// The days an EDTF value can mean, and how it was qualified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DateBounds {
    /// The first day the value can mean, as [`quantize_date`] counts; `None`
    /// for an open (`..`) or unknown (empty) start.
    pub lower: Option<i64>,
    /// The last day the value can mean, INCLUSIVE, as [`quantize_date_upper`]
    /// counts; `None` for an open or unknown end.
    pub upper: Option<i64>,
    /// `~` or `%` anywhere in the value. The bounds are as written, not widened.
    pub approximate: bool,
    /// `?` or `%` anywhere in the value.
    pub uncertain: bool,
}

/// An EDTF value's bounds and qualifiers, or `None` if it can't be read.
///
/// Reads a date (`YYYY[-MM[-DD]]`, as [`quantize_date`], whose values it gives
/// the same bounds with neither flag), and EDTF's:
/// * qualifiers `?` (uncertain), `~` (approximate), `%` (both) after a date;
/// * seasons `21`-`24` in place of a month, as the northern hemisphere's
///   meteorological quarters: spring March-May, summer June-August, autumn
///   September-November, winter December to the end of the next February;
/// * unspecified digits `X` in the year, month or day (`08XX` is 800-899);
/// * intervals `start/end`, whose ends may differ in precision, with an open
///   (`..`) or unknown (empty) end giving `None` for that bound.
///
/// A qualifier on either end of an interval flags the whole value. Not read
/// (`None`): sets (`[..]`, `{..}`), the level 2 seasons 25-41, `Y` years,
/// exponents, significant digits, and qualifiers inside a date
/// (`2004?-06-11`).
pub fn quantize_edtf(s: &str) -> Option<DateBounds> {
    let s = s.trim();
    let (start, end) = match s.split_once('/') {
        Some((start, end)) => {
            let read = |end: &str| match end {
                "" | ".." => Some(None),
                end => edtf_date(end).map(Some),
            };
            (read(start)?, read(end)?)
        }
        None => {
            // A single date may carry a time, which is dropped to its day.
            let date = s.split(['T', ' ']).next().unwrap_or(s);
            let one = edtf_date(date)?;
            (Some(one), Some(one))
        }
    };
    if start.is_none() && end.is_none() {
        return None;
    }
    let lower = start.map(|d| d.lower);
    let upper = end.map(|d| d.upper);
    if let (Some(lower), Some(upper)) = (lower, upper) {
        if lower > upper {
            return None;
        }
    }
    let flagged = |f: fn(&EdtfDate) -> bool| start.iter().chain(end.iter()).any(f);
    Some(DateBounds {
        lower,
        upper,
        approximate: flagged(|d| d.approximate),
        uncertain: flagged(|d| d.uncertain),
    })
}

/// One EDTF date: its first and last day, and its qualifiers.
#[derive(Debug, Clone, Copy)]
struct EdtfDate {
    lower: i64,
    upper: i64,
    approximate: bool,
    uncertain: bool,
}

/// `[-]YYYY[-MM[-DD]]` with `X` digits, a season for a month, and a trailing
/// qualifier.
fn edtf_date(s: &str) -> Option<EdtfDate> {
    let date = s.trim_end_matches(['?', '~', '%']);
    let qualifiers = &s[date.len()..];
    let approximate = qualifiers.contains(['~', '%']);
    let uncertain = qualifiers.contains(['?', '%']);
    let (neg, rest) = match date.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, date),
    };
    let mut parts = rest.split('-');
    let (year_lo, year_hi) = unspecified(parts.next()?)?;
    let (year_lo, year_hi) = if neg {
        (-year_hi, -year_lo)
    } else {
        (year_lo, year_hi)
    };
    let month = parts.next();
    let day = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let (lower, upper) = match month {
        None => (
            days_from_civil(year_lo, 1, 1),
            days_from_civil(year_hi, 12, 31),
        ),
        Some(month) => {
            let (month_lo, month_hi) = unspecified(month)?;
            if day.is_none() && (21..=24).contains(&month_lo) && month_lo == month_hi {
                // A season: three months, winter's ending in the next year.
                let first = (month_lo - 21) * 3 + 3;
                let (last_year, last) = match first + 2 {
                    14 => (year_hi + 1, 2),
                    last => (year_hi, last),
                };
                (
                    days_from_civil(year_lo, first, 1),
                    days_from_civil(last_year, last, days_in_month(last_year, last)),
                )
            } else {
                // Unspecified digits narrow to real months; written ones must be one.
                if !month.contains('X') && !(1..=12).contains(&month_lo) {
                    return None;
                }
                let (month_lo, month_hi) = (month_lo.max(1), month_hi.min(12));
                if month_lo > month_hi {
                    return None;
                }
                let (day_lo, day_hi) = match day {
                    None => (1, days_in_month(year_hi, month_hi)),
                    Some(day) => {
                        let (day_lo, day_hi) = unspecified(day)?;
                        let written = !day.contains('X');
                        if written && day_lo == 0 {
                            return None;
                        }
                        let day_lo = day_lo.max(1);
                        if day_lo > days_in_month(year_lo, month_lo)
                            || (written && day_hi > days_in_month(year_hi, month_hi))
                        {
                            return None;
                        }
                        (day_lo, day_hi.min(days_in_month(year_hi, month_hi)))
                    }
                };
                (
                    days_from_civil(year_lo, month_lo, day_lo),
                    days_from_civil(year_hi, month_hi, day_hi),
                )
            }
        }
    };
    Some(EdtfDate {
        lower,
        upper,
        approximate,
        uncertain,
    })
}

/// Digits, any of them `X` (unspecified) → the least and greatest values.
fn unspecified(s: &str) -> Option<(i64, i64)> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit() || b == b'X') {
        return None;
    }
    Some((
        s.replace('X', "0").parse().ok()?,
        s.replace('X', "9").parse().ok()?,
    ))
}

/// [`quantize_edtf`] for the bindings: `{lower, upper, approximate,
/// uncertain}`, or `null` if the value can't be read.
pub fn quantize_edtf_json(s: &str) -> serde_json::Value {
    serde_json::to_value(quantize_edtf(s)).unwrap_or(serde_json::Value::Null)
}

/// Days in a month of the proleptic Gregorian calendar.
fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days from 1970-01-01 to the given civil (proleptic Gregorian) date.
///
/// Howard Hinnant's `days_from_civil` — the canonical algorithm; exact for all
/// dates, handles negative years, returns a signed count. `m` in `[1,12]`, `d`
/// in `[1,31]` (validated by the caller).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146097 + doe - 719468
}

/// The sortable integer an extension's `Ordered` index spec carries: its one
/// key, in base 10 (see `IndexClass::Ordered`). `None` for another class, no
/// key, or a key that is not an `i64`. This is the emitter's reading of a
/// tile value's spec.
pub fn ordered_key(spec: &crate::IndexSpec) -> Option<i64> {
    if !matches!(spec.class, crate::IndexClass::Ordered) {
        return None;
    }
    spec.keys.first()?.parse().ok()
}

/// A query bound `raw` (as a person writes it, e.g. `"P7D"`) for a field of
/// an extension's ordered `datatype`, read exactly as the emitter read the
/// field's values: through the handler's `coerce`, then its `index_spec`
/// ([`ordered_key`]). The result is `(lower, upper)`; these datatypes'
/// values are one key wide, so the two are equal.
///
/// `None` without a capable handler for `datatype`, or for a bound it refuses.
pub fn ordered_bounds(
    registry: &crate::extension_type_registry::ExtensionTypeRegistry,
    datatype: &str,
    raw: &str,
    config: Option<&serde_json::Value>,
) -> Option<(i64, i64)> {
    let coerced = registry
        .coerce(
            datatype,
            &serde_json::Value::String(raw.to_string()),
            config,
        )
        .ok()??;
    if coerced.error.is_some() {
        return None;
    }
    let key = ordered_key(&registry.index_spec(datatype, &coerced.tile_data, config)?)?;
    Some((key, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_is_zero() {
        assert_eq!(quantize_date("1970-01-01"), Some(0));
    }

    #[test]
    fn upper_bound_is_the_last_day_covered() {
        assert_eq!(quantize_date_upper("1970"), quantize_date("1970-12-31"));
        assert_eq!(quantize_date_upper("1970-04"), quantize_date("1970-04-30"));
        assert_eq!(quantize_date_upper("2000-02"), quantize_date("2000-02-29"));
        assert_eq!(quantize_date_upper("1900-02"), quantize_date("1900-02-28"));
        assert_eq!(
            quantize_date_upper("1970-04-15"),
            quantize_date("1970-04-15")
        );
        assert_eq!(quantize_date_upper("-0044"), quantize_date("-0044-12-31"));
        assert_eq!(
            quantize_date_upper("1850-21"),
            None,
            "seasons aren't months"
        );
        assert_eq!(quantize_date_upper("not a date"), None);
    }

    #[test]
    fn ordering_is_monotonic_including_pre_1970() {
        // A strictly increasing sequence of dates must map to strictly
        // increasing keys — the whole point, and the property a range query
        // relies on. Pre-1970 must sort BELOW the epoch (negative).
        let dates = [
            "-0044-03-15", // Ides of March, 44 BCE
            "1215-06-15",  // Magna Carta
            "1969-12-31",
            "1970-01-01",
            "1970-01-02",
            "2000-02-29", // leap day
            "2020-05-01",
            "2024-12-31",
        ];
        let keys: Vec<i64> = dates.iter().map(|d| quantize_date(d).unwrap()).collect();
        assert_eq!(keys[3], 0, "epoch");
        assert!(keys[2] < 0, "1969 sorts below the epoch");
        for w in keys.windows(2) {
            assert!(
                w[0] < w[1],
                "dates map to strictly increasing keys: {keys:?}"
            );
        }
    }

    #[test]
    fn precision_defaults_and_time_suffix() {
        assert_eq!(quantize_date("2020"), quantize_date("2020-01-01"));
        assert_eq!(quantize_date("2020-05"), quantize_date("2020-05-01"));
        // A time suffix is dropped to day precision.
        assert_eq!(
            quantize_date("2020-05-01T13:45:00Z"),
            quantize_date("2020-05-01")
        );
    }

    #[test]
    fn known_offsets() {
        assert_eq!(quantize_date("1971-01-01"), Some(365));
        assert_eq!(quantize_date("1972-01-01"), Some(730)); // 1971 not a leap year
        assert_eq!(quantize_date("1973-01-01"), Some(1096)); // 1972 WAS a leap year
    }

    #[test]
    fn garbage_is_none() {
        assert_eq!(quantize_date("not-a-date"), None);
        assert_eq!(quantize_date(""), None);
        assert_eq!(quantize_date("2020-13-01"), None); // month 13
        assert_eq!(quantize_date("2020-01-32"), None); // day 32
        assert_eq!(quantize_date("2021-02-29"), None); // not a leap year
        assert_eq!(quantize_date("2020-00"), None);
    }

    #[test]
    fn a_partly_readable_date_is_none_not_its_year() {
        for value in [
            "1850-01/1860",
            "2004-06~",
            "0812-21",
            "0812-XX",
            "1850-01-01-02",
        ] {
            assert_eq!(quantize_date(value), None, "{value}");
            assert_eq!(quantize_date_upper(value), None, "{value}");
        }
    }

    /// A calendar date's day number, `-YYYY` for years before 1.
    fn day(date: &str) -> i64 {
        quantize_date(date).unwrap()
    }

    fn bounds(lower: Option<&str>, upper: Option<&str>) -> DateBounds {
        DateBounds {
            lower: lower.map(day),
            upper: upper.map(day),
            approximate: false,
            uncertain: false,
        }
    }

    #[test]
    fn edtf_forms_give_their_bounds() {
        let plain = |value: &str, lower: &str, upper: &str| {
            assert_eq!(
                quantize_edtf(value),
                Some(bounds(Some(lower), Some(upper))),
                "{value}"
            );
        };
        plain("0812", "0812-01-01", "0812-12-31");
        plain("-0400", "-0400-01-01", "-0400-12-31");
        plain("0000", "0000-01-01", "0000-12-31");
        assert_eq!(day("0000-01-01"), -719528);
        plain("0812-03", "0812-03-01", "0812-03-31");
        plain("0812-03-15", "0812-03-15", "0812-03-15");
        plain("0812-21", "0812-03-01", "0812-05-31");
        plain("0812-22", "0812-06-01", "0812-08-31");
        plain("0812-23", "0812-09-01", "0812-11-30");
        plain("0812-24", "0812-12-01", "0813-02-28");
        plain("0811-24", "0811-12-01", "0812-02-29");
        plain("08XX", "0800-01-01", "0899-12-31");
        plain("-04XX", "-0499-01-01", "-0400-12-31");
        plain("0812-XX", "0812-01-01", "0812-12-31");
        plain("0812-03-XX", "0812-03-01", "0812-03-31");
        plain("0800/0812", "0800-01-01", "0812-12-31");
        plain("1850-01/1860", "1850-01-01", "1860-12-31");
        plain("2020-05-01T13:45:00Z", "2020-05-01", "2020-05-01");

        let open = |value: &str, lower: Option<&str>, upper: Option<&str>| {
            assert_eq!(quantize_edtf(value), Some(bounds(lower, upper)), "{value}");
        };
        open("../0812", None, Some("0812-12-31"));
        open("/0812", None, Some("0812-12-31"));
        open("0812/..", Some("0812-01-01"), None);
        open("0812/", Some("0812-01-01"), None);

        let flagged = |value: &str, lower: &str, upper: &str, approximate, uncertain| {
            assert_eq!(
                quantize_edtf(value),
                Some(DateBounds {
                    approximate,
                    uncertain,
                    ..bounds(Some(lower), Some(upper))
                }),
                "{value}"
            );
        };
        flagged("0812?", "0812-01-01", "0812-12-31", false, true);
        flagged("-0400~", "-0400-01-01", "-0400-12-31", true, false);
        flagged("0812%", "0812-01-01", "0812-12-31", true, true);
        flagged("2004-06~", "2004-06-01", "2004-06-30", true, false);
        flagged("-1188~/-0188~", "-1188-01-01", "-0188-12-31", true, false);
        flagged("0800/0812?", "0800-01-01", "0812-12-31", false, true);
    }

    #[test]
    fn edtf_out_of_scope_or_unreadable_is_none() {
        for value in [
            "",
            "/",
            "../..",
            "[1667,1668]",
            "{1667,1668}",
            "0812-25",
            "Y170000002",
            "1950S2",
            "2004?-06-11",
            "0812-13",
            "0812-00",
            "0812-02-30",
            "0812-02-00",
            "0812-21-01",
            "0812/0800",
            "0812/0813/0814",
            "spring",
        ] {
            assert_eq!(quantize_edtf(value), None, "{value}");
        }
    }

    /// `YYYY-MM-DD`, `-YYYY-MM-DD` before year 1.
    fn ymd(year: i64, month: i64, day: i64) -> String {
        let sign = if year < 0 { "-" } else { "" };
        format!("{sign}{:04}-{month:02}-{day:02}", year.abs())
    }

    #[test]
    fn every_day_from_2000_bce_to_1000_follows_the_last() {
        // Day by day across year 0 and the leap rule on both sides of it: each
        // date is one more than the one before, so the count is exact.
        let mut previous = None;
        for year in -2000..=1000 {
            let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
            assert_eq!(days_in_month(year, 2) == 29, leap, "{year}");
            for month in 1..=12 {
                for d in 1..=days_in_month(year, month) {
                    let date = ymd(year, month, d);
                    let key = quantize_date(&date).unwrap();
                    if let Some(previous) = previous {
                        assert_eq!(key, previous + 1, "{date}");
                    }
                    let edtf = quantize_edtf(&date).unwrap();
                    assert_eq!((edtf.lower, edtf.upper), (Some(key), Some(key)), "{date}");
                    previous = Some(key);
                }
            }
            // A year's and its months' bounds agree with the two date functions.
            let y = &ymd(year, 1, 1)[..ymd(year, 1, 1).len() - 6];
            for value in [y.to_string(), format!("{y}-02"), format!("{y}-12")] {
                let edtf = quantize_edtf(&value).unwrap();
                assert_eq!(edtf.lower, quantize_date(&value), "{value}");
                assert_eq!(edtf.upper, quantize_date_upper(&value), "{value}");
            }
        }
        assert_eq!(previous, Some(day("1000-12-31")));
    }

    #[test]
    fn edtf_lower_bounds_increase_with_the_date() {
        let values = [
            "-1200",
            "-0400-21",
            "-0001-12-31",
            "0000",
            "0812-03",
            "0812-03-15",
            "1000-24",
        ];
        let lowers: Vec<i64> = values
            .iter()
            .map(|v| quantize_edtf(v).unwrap().lower.unwrap())
            .collect();
        for w in lowers.windows(2) {
            assert!(w[0] < w[1], "{lowers:?}");
        }
    }

    /// Counts the `x`s in a string; its tile value is the count.
    struct Tally;

    impl crate::extension_type_registry::ExtensionTypeHandler for Tally {
        fn capabilities(&self) -> crate::HandlerCapabilities {
            crate::HandlerCapabilities {
                can_coerce: true,
                can_index: true,
                ..Default::default()
            }
        }

        fn coerce(
            &self,
            value: &serde_json::Value,
            _config: Option<&serde_json::Value>,
        ) -> Result<crate::type_coercion::CoercionResult, crate::ExtensionError> {
            let text = value.as_str().unwrap_or_default();
            if text.chars().any(|c| c != 'x') {
                return Err(crate::ExtensionError::new("tally: only x".to_string()));
            }
            let count = serde_json::json!(text.len());
            Ok(crate::type_coercion::CoercionResult::success(
                count.clone(),
                count,
            ))
        }

        fn index_spec(
            &self,
            value: &serde_json::Value,
            _config: Option<&serde_json::Value>,
        ) -> Result<Option<crate::IndexSpec>, crate::ExtensionError> {
            Ok(Some(crate::IndexSpec {
                class: crate::IndexClass::Ordered,
                keys: vec![value.to_string()],
            }))
        }
    }

    #[test]
    fn an_extensions_bounds_are_its_own_reading_of_the_value() {
        let mut registry = crate::extension_type_registry::ExtensionTypeRegistry::new();
        registry.register("tally", std::sync::Arc::new(Tally));
        assert_eq!(
            ordered_bounds(&registry, "tally", "xxx", None),
            Some((3, 3))
        );
        assert_eq!(ordered_bounds(&registry, "tally", "xy", None), None);
        assert_eq!(ordered_bounds(&registry, "unknown", "xxx", None), None);

        let spec = |class, keys: &[&str]| crate::IndexSpec {
            class,
            keys: keys.iter().map(|k| k.to_string()).collect(),
        };
        assert_eq!(
            ordered_key(&spec(crate::IndexClass::Ordered, &["-12"])),
            Some(-12)
        );
        assert_eq!(
            ordered_key(&spec(crate::IndexClass::Ordered, &["P7D"])),
            None
        );
        assert_eq!(ordered_key(&spec(crate::IndexClass::Link, &["7"])), None);
    }
}
