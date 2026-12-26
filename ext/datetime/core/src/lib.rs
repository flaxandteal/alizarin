//! The `duration` and `relative-time` datatypes: a length of time, and a
//! position counted from a named epoch, both held as whole **ticks** on the
//! node's scale (`notes/datetime-extension-design.md`).
//!
//! - **Node config**: `{"unit", "precision", "epochRequired", "epochDefault",
//!   "display"}`.
//!   `unit` is `second`, `hour` or `day` (fixed) or `month` or `year`
//!   (calendar); one tick is `10^-precision` of it. The two families never
//!   convert. The scale and `epochDefault` are fixed once set
//!   ([`check_node_config`]): a change would reinterpret every stored value.
//! - **Tile value**: `{"ticks": n}`, plus `"epoch"` on a `relative-time`
//!   counted from other than the node's default. `n` stays within ±(2^53 − 1),
//!   so JavaScript holds it exactly.
//! - **Text**: ISO 8601 durations in, and out unless `display` asks for a
//!   friendly form ([`Display`]), which changes nothing stored and may
//!   change at any time. Parsing is jiff's (TC39
//!   Temporal's rules); a precision above 9 or below 0 moves the decimal point
//!   of every number first, so jiff reads the value on the node's scale.
//! - **Index**: `Ordered`, one key, the ticks. No value, and a
//!   `relative-time` on another epoch than the node's, are `Ordered` with no
//!   key: the class is the field's, whatever one value holds.

use serde_json::{json, Value};

use alizarin_extension_api::{IndexClass, IndexSpec};

pub mod c_abi;

/// A length of time.
pub const DURATION: &str = "duration";
/// A position counted from an epoch.
pub const RELATIVE_TIME: &str = "relative-time";

/// What the datatypes bring with them: nothing beyond their handlers.
pub const DECLARATIONS: &str = "{}";

/// The largest tick count JavaScript's numbers hold exactly.
pub const MAX_TICKS: i64 = (1 << 53) - 1;

/// The finest and coarsest precision a node may set.
const PRECISION_RANGE: std::ops::RangeInclusive<i32> = -15..=15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Second,
    Hour,
    Day,
    Month,
    Year,
}

impl Unit {
    fn parse(name: &str) -> Option<Unit> {
        Some(match name {
            "second" => Unit::Second,
            "hour" => Unit::Hour,
            "day" => Unit::Day,
            "month" => Unit::Month,
            "year" => Unit::Year,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Unit::Second => "second",
            Unit::Hour => "hour",
            Unit::Day => "day",
            Unit::Month => "month",
            Unit::Year => "year",
        }
    }

    fn is_calendar(self) -> bool {
        matches!(self, Unit::Month | Unit::Year)
    }

    /// The unit's length in its family's base: seconds, or months.
    fn base(self) -> i128 {
        match self {
            Unit::Second => 1,
            Unit::Hour => 3600,
            Unit::Day => 86400,
            Unit::Month => 1,
            Unit::Year => 12,
        }
    }
}

/// A node's scale: one tick is `10^-precision` of `unit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scale {
    pub unit: Unit,
    pub precision: i32,
}

/// How a node's values are displayed: config `display`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Display {
    /// `"iso"`, the default: the canonical ISO 8601 duration, `PT8H38M24S`.
    #[default]
    Iso,
    /// `"friendly:verbose"`: `8 hours 38 minutes 24 seconds`.
    Verbose,
    /// `"friendly:short"`: `8hrs 38mins 24secs`.
    Short,
    /// `"friendly:compact"`: `8h 38m 24s`.
    Compact,
}

impl Display {
    fn parse(name: &str) -> Option<Display> {
        Some(match name {
            "iso" => Display::Iso,
            "friendly:verbose" => Display::Verbose,
            "friendly:short" => Display::Short,
            "friendly:compact" => Display::Compact,
            _ => return None,
        })
    }
}

/// A node's config, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub scale: Scale,
    pub epoch_required: bool,
    pub epoch_default: Option<String>,
    pub display: Display,
}

/// Read a node's raw config for `datatype`. An error names what is wrong.
pub fn config(datatype: &str, raw: Option<&Value>) -> Result<Config, String> {
    let empty = json!({});
    let raw = raw.filter(|r| !r.is_null()).unwrap_or(&empty);
    let unit_name = raw.get("unit").and_then(Value::as_str).ok_or_else(|| {
        format!("{datatype}: the node's config needs a unit (second, hour, day, month or year)")
    })?;
    let unit = Unit::parse(unit_name).ok_or_else(|| {
        format!("{datatype}: unknown unit '{unit_name}' (second, hour, day, month or year)")
    })?;
    let precision = match raw.get("precision") {
        None | Some(Value::Null) => 0,
        Some(p) => p
            .as_i64()
            .and_then(|p| i32::try_from(p).ok())
            .filter(|p| PRECISION_RANGE.contains(p))
            .ok_or_else(|| {
                format!("{datatype}: precision must be a whole number from -15 to 15")
            })?,
    };
    if unit.is_calendar() && precision > 0 {
        return Err(format!(
            "{datatype}: a {} node counts whole {}s: its precision cannot be above 0",
            unit.name(),
            unit.name()
        ));
    }
    let epoch_required = raw.get("epochRequired");
    let epoch_default = raw.get("epochDefault");
    if datatype == DURATION && (epoch_required.is_some() || epoch_default.is_some()) {
        return Err(format!(
            "{datatype}: a duration has no epoch (epochRequired and epochDefault are for relative-time)"
        ));
    }
    let epoch_required = match epoch_required {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(format!("{datatype}: epochRequired must be true or false")),
    };
    let epoch_default = match epoch_default {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(_) => return Err(format!("{datatype}: epochDefault must be a non-empty name")),
    };
    let display = match raw.get("display") {
        None | Some(Value::Null) => Display::Iso,
        Some(d) => d.as_str().and_then(Display::parse).ok_or_else(|| {
            format!(
                "{datatype}: display must be iso, friendly:verbose, friendly:short or \
                 friendly:compact"
            )
        })?,
    };
    Ok(Config {
        scale: Scale { unit, precision },
        epoch_required,
        epoch_default,
        display,
    })
}

/// Whether a node may take config `new`, given its current `old` (none for a
/// new node). `new` must be valid; the scale and `epochDefault` of a valid
/// `old` cannot change, as every stored value is read through them.
pub fn check_node_config(datatype: &str, old: Option<&Value>, new: &Value) -> Result<(), String> {
    let new = config(datatype, Some(new))?;
    let Some(old) = old.and_then(|o| config(datatype, Some(o)).ok()) else {
        return Ok(());
    };
    if old.scale != new.scale {
        return Err(format!(
            "{datatype}: the node's scale is fixed once set ({}, precision {}): a change would \
             reinterpret every value stored on it",
            old.scale.unit.name(),
            old.scale.precision
        ));
    }
    if old.epoch_default != new.epoch_default {
        return Err(format!(
            "{datatype}: the node's epochDefault is fixed once set: a change would move every \
             value counted from it"
        ));
    }
    Ok(())
}

fn pow10(exponent: u32) -> i128 {
    10i128.pow(exponent)
}

/// `text` with the decimal point of every number moved `by` places (right
/// if positive), so `PT0.000000000000001S` by 6 is `PT0.000000001S`.
fn shift_numbers(text: &str, by: i32) -> String {
    let mut out = String::with_capacity(text.len() + by.unsigned_abs() as usize);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if !c.is_ascii_digit() {
            out.push(c);
            continue;
        }
        let mut whole = c.to_string();
        while let Some(d) = chars.peek().filter(|d| d.is_ascii_digit()) {
            whole.push(*d);
            chars.next();
        }
        let mut fraction = String::new();
        if matches!(chars.peek(), Some('.') | Some(',')) {
            chars.next();
            while let Some(d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                fraction.push(*d);
                chars.next();
            }
        }
        let digits = format!("{whole}{fraction}");
        let point = whole.len() as i64 + by as i64;
        let (int_part, frac_part) = if point <= 0 {
            (
                "0".to_string(),
                format!("{}{digits}", "0".repeat((-point) as usize)),
            )
        } else if point as usize >= digits.len() {
            (
                format!("{digits}{}", "0".repeat(point as usize - digits.len())),
                String::new(),
            )
        } else {
            (
                digits[..point as usize].to_string(),
                digits[point as usize..].to_string(),
            )
        };
        let int_part = int_part.trim_start_matches('0');
        out.push_str(if int_part.is_empty() { "0" } else { int_part });
        let frac_part = frac_part.trim_end_matches('0');
        if !frac_part.is_empty() {
            out.push('.');
            out.push_str(frac_part);
        }
    }
    out
}

/// The decimal shift a scale reads its input with: up for precision above
/// 9 (jiff's finest unit is the nanosecond), down for precision below 0.
fn shift_for(scale: Scale) -> i32 {
    match scale.precision {
        p if p > 9 && !scale.unit.is_calendar() => p - 9,
        p if p < 0 => p,
        _ => 0,
    }
}

/// `text` (an ISO 8601 duration) as ticks on `scale`. Refused if jiff
/// refuses it, if it mixes families, or if it falls between ticks or out
/// of range.
pub fn parse(datatype: &str, text: &str, scale: Scale) -> Result<i64, String> {
    let text = text.trim();
    let shift = shift_for(scale);
    let read = if shift == 0 {
        text.to_string()
    } else {
        shift_numbers(text, shift)
    };
    let span: jiff::Span = read.parse().map_err(|e: jiff::Error| {
        if shift == 0 {
            format!("{datatype}: '{text}' is not an ISO 8601 duration: {e}")
        } else {
            format!(
                "{datatype}: '{text}', read on this node's scale ({}, precision {}) as '{read}', \
                 is refused: {e}",
                scale.unit.name(),
                scale.precision
            )
        }
    })?;
    let between_ticks = || {
        format!(
            "{datatype}: '{text}' falls between this node's ticks ({}, precision {})",
            scale.unit.name(),
            scale.precision
        )
    };
    // The value in the family's base, in units of 10^-(9 + shift) for the
    // fixed family (jiff's nanoseconds of the shifted text) and 10^-shift
    // for the calendar one.
    let (amount, exponent): (i128, i32) = if scale.unit.is_calendar() {
        let fixed = span.get_weeks() != 0
            || span.get_days() != 0
            || span.get_hours() != 0
            || span.get_minutes() != 0
            || span.get_seconds() != 0
            || span.get_milliseconds() != 0
            || span.get_microseconds() != 0
            || span.get_nanoseconds() != 0;
        if fixed {
            return Err(format!(
                "{datatype}: '{text}' has weeks, days or a time, but this node counts {}s, a \
                 calendar unit: the two never convert",
                scale.unit.name()
            ));
        }
        (
            span.get_years() as i128 * 12 + span.get_months() as i128,
            -shift,
        )
    } else {
        if span.get_years() != 0 || span.get_months() != 0 {
            return Err(format!(
                "{datatype}: '{text}' has years or months, which have no fixed length, but this \
                 node counts {}s: the two never convert",
                scale.unit.name()
            ));
        }
        let ns = ((span.get_weeks() as i128 * 7 + span.get_days() as i128) * 86400
            + span.get_hours() as i128 * 3600
            + span.get_minutes() as i128 * 60
            + span.get_seconds() as i128)
            * 1_000_000_000
            + span.get_milliseconds() as i128 * 1_000_000
            + span.get_microseconds() as i128 * 1_000
            + span.get_nanoseconds() as i128;
        (ns, -(9 + shift))
    };
    // ticks = amount × 10^exponent × 10^precision / base, where the shift
    // makes exponent + precision ≤ 0.
    let down = -(exponent + scale.precision);
    debug_assert!(down >= 0, "the shift keeps the division exact");
    let divisor = scale.unit.base() * pow10(down as u32);
    if amount % divisor != 0 {
        return Err(between_ticks());
    }
    i64::try_from(amount / divisor)
        .ok()
        .filter(|t| t.abs() <= MAX_TICKS)
        .ok_or_else(|| {
            format!("{datatype}: '{text}' is out of range: this node holds ±{MAX_TICKS} ticks")
        })
}

/// `ticks` on `scale` as a canonical ISO 8601 duration: `P1DT12H`, not
/// `PT36H`, on a fixed node; `P1Y6M`, not `P18M`, on a calendar one.
pub fn format(ticks: i64, scale: Scale) -> String {
    let sign = if ticks < 0 { "-" } else { "" };
    let magnitude = (ticks as i128).abs();
    if scale.unit.is_calendar() {
        // In months: a tick is 10^-precision units, precision ≤ 0.
        let months = magnitude * scale.unit.base() * pow10((-scale.precision) as u32);
        let (years, months) = (months / 12, months % 12);
        let mut out = format!("{sign}P");
        if years != 0 {
            out.push_str(&format!("{years}Y"));
        }
        if months != 0 || years == 0 {
            out.push_str(&format!("{months}M"));
        }
        if years == 0 && months == 0 {
            return format!("P0{}", if scale.unit == Unit::Year { "Y" } else { "M" });
        }
        return out;
    }
    // In 10^-p seconds, with p ≥ 0.
    let (total, p) = if scale.precision >= 0 {
        (magnitude * scale.unit.base(), scale.precision as u32)
    } else {
        (
            magnitude * scale.unit.base() * pow10((-scale.precision) as u32),
            0,
        )
    };
    let per_second = pow10(p);
    let (seconds, fraction) = (total / per_second, total % per_second);
    let (days, rest) = (seconds / 86400, seconds % 86400);
    let (hours, minutes, secs) = (rest / 3600, rest % 3600 / 60, rest % 60);
    let mut out = format!("{sign}P");
    if days != 0 {
        out.push_str(&format!("{days}D"));
    }
    if hours != 0 || minutes != 0 || secs != 0 || fraction != 0 {
        out.push('T');
        if hours != 0 {
            out.push_str(&format!("{hours}H"));
        }
        if minutes != 0 {
            out.push_str(&format!("{minutes}M"));
        }
        if secs != 0 || fraction != 0 {
            out.push_str(&secs.to_string());
            if fraction != 0 {
                let digits = format!("{fraction:0width$}", width = p as usize);
                out.push('.');
                out.push_str(digits.trim_end_matches('0'));
            }
            out.push('S');
        }
    }
    if days == 0 && out.len() == sign.len() + 1 {
        return "PT0S".to_string();
    }
    out
}

/// A tile value, read: its ticks and its own epoch, if it names one.
fn read_tile(datatype: &str, value: &Value) -> Result<(i64, Option<String>), String> {
    let ticks = value
        .get("ticks")
        .and_then(Value::as_i64)
        .filter(|t| t.abs() <= MAX_TICKS)
        .ok_or_else(|| {
            format!("{datatype}: a value is an ISO 8601 duration or {{\"ticks\": n}}, with n within ±{MAX_TICKS}")
        })?;
    let epoch = match value.get("epoch") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if !s.is_empty() && datatype == RELATIVE_TIME => Some(s.clone()),
        Some(_) if datatype == DURATION => {
            return Err(format!("{datatype}: a duration has no epoch"));
        }
        Some(_) => return Err(format!("{datatype}: epoch must be a non-empty name")),
    };
    Ok((ticks, epoch))
}

/// Coerce a value against the node's config: `(tile value, display value)`.
/// Takes an ISO 8601 duration, or a tile value `{"ticks", "epoch"?}`; null or
/// an empty string is no value.
pub fn coerce(
    datatype: &str,
    value: &Value,
    raw_config: Option<&Value>,
) -> Result<(Value, Value), String> {
    coerce_with(datatype, value, &config(datatype, raw_config)?)
}

/// [`coerce`], with the node's config already read (a binding that holds it
/// per node reads it once).
pub fn coerce_with(
    datatype: &str,
    value: &Value,
    config: &Config,
) -> Result<(Value, Value), String> {
    match value {
        Value::Null => Ok((Value::Null, Value::Null)),
        Value::String(s) => coerce_text(datatype, s, config),
        Value::Object(_) => {
            let (ticks, epoch) = read_tile(datatype, value)?;
            tile_and_display(datatype, ticks, epoch, config)
        }
        other => Err(format!(
            "{datatype}: expected an ISO 8601 duration or {{\"ticks\": n}}, got {other}"
        )),
    }
}

/// [`coerce_with`] for text, the usual input: an ISO 8601 duration, or an
/// empty string for no value.
pub fn coerce_text(datatype: &str, text: &str, config: &Config) -> Result<(Value, Value), String> {
    if text.trim().is_empty() {
        return Ok((Value::Null, Value::Null));
    }
    let ticks = parse(datatype, text, config.scale)?;
    tile_and_display(datatype, ticks, None, config)
}

/// The tile value and display value for `ticks`, from `epoch` if named.
fn tile_and_display(
    datatype: &str,
    ticks: i64,
    epoch: Option<String>,
    config: &Config,
) -> Result<(Value, Value), String> {
    if datatype == RELATIVE_TIME
        && config.epoch_required
        && epoch.is_none()
        && config.epoch_default.is_none()
    {
        return Err(format!(
            "{datatype}: the node needs an epoch on every value, and has no epochDefault"
        ));
    }
    // The default is not written into the tile: a value without an epoch is
    // counted from it, and it cannot change.
    let epoch = epoch.filter(|e| Some(e) != config.epoch_default.as_ref());
    let mut tile = json!({"ticks": ticks});
    let mut display = json!({"ticks": ticks, "iso": format(ticks, config.scale)});
    if let Some(epoch) = &epoch {
        tile["epoch"] = json!(epoch);
        display["epoch"] = json!(epoch);
    }
    Ok((tile, display))
}

/// A value's display text: its canonical ISO 8601 duration, or with a
/// `friendly:` display, jiff's friendly form of it (English only, whatever
/// the language asked for), and the ISO form where jiff can't hold the
/// value (beyond 19,998 years, or finer than a nanosecond).
pub fn render_display(
    datatype: &str,
    value: &Value,
    raw_config: Option<&Value>,
) -> Result<Option<String>, String> {
    if value.is_null() {
        return Ok(None);
    }
    render_display_with(datatype, value, &config(datatype, raw_config)?)
}

/// [`render_display`], with the node's config already read.
pub fn render_display_with(
    datatype: &str,
    value: &Value,
    config: &Config,
) -> Result<Option<String>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let (ticks, _) = read_tile(datatype, value)?;
    let iso = format(ticks, config.scale);
    Ok(Some(friendly(&iso, config.display).unwrap_or(iso)))
}

/// `iso` in `display`'s friendly form: `None` for [`Display::Iso`], or a
/// value jiff can't hold. A negative value takes a sign, not jiff's "ago".
fn friendly(iso: &str, display: Display) -> Option<String> {
    use jiff::fmt::friendly::{Designator, Direction, Spacing, SpanPrinter};
    let (designator, spacing) = match display {
        Display::Iso => return None,
        Display::Verbose => (Designator::Verbose, Spacing::BetweenUnitsAndDesignators),
        Display::Short => (Designator::Short, Spacing::BetweenUnits),
        Display::Compact => (Designator::Compact, Spacing::BetweenUnits),
    };
    let span: jiff::Span = iso.parse().ok()?;
    Some(
        SpanPrinter::new()
            .designator(designator)
            .spacing(spacing)
            .direction(Direction::Sign)
            .span_to_string(&span),
    )
}

/// A value's `Ordered` index spec: its ticks. No value, or a `relative-time`
/// counted from another epoch than the node's, is `Ordered` with no keys, so
/// a host asking about a null value learns the field's class.
pub fn index_spec(
    datatype: &str,
    value: &Value,
    raw_config: Option<&Value>,
) -> Result<Option<IndexSpec>, String> {
    if value.is_null() {
        return Ok(Some(ordered(Vec::new())));
    }
    index_spec_with(datatype, value, &config(datatype, raw_config)?)
}

/// [`index_spec`], with the node's config already read.
pub fn index_spec_with(
    datatype: &str,
    value: &Value,
    config: &Config,
) -> Result<Option<IndexSpec>, String> {
    if value.is_null() {
        return Ok(Some(ordered(Vec::new())));
    }
    let (ticks, epoch) = read_tile(datatype, value)?;
    if epoch.is_some() && epoch != config.epoch_default {
        return Ok(Some(ordered(Vec::new())));
    }
    Ok(Some(ordered(vec![ticks.to_string()])))
}

fn ordered(keys: Vec<String>) -> IndexSpec {
    IndexSpec {
        class: IndexClass::Ordered,
        keys,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale(unit: Unit, precision: i32) -> Scale {
        Scale { unit, precision }
    }

    #[test]
    fn numbers_shift_both_ways() {
        assert_eq!(shift_numbers("PT0.000000000000001S", 6), "PT0.000000001S");
        assert_eq!(shift_numbers("PT1M0,5S", 6), "PT1000000M500000S");
        assert_eq!(shift_numbers("P1234000Y", -3), "P1234Y");
        assert_eq!(shift_numbers("P1234567Y", -3), "P1234.567Y");
        assert_eq!(shift_numbers("-P5D", -3), "-P0.005D");
    }

    #[test]
    fn fixed_values_read_to_ticks() {
        let day2 = scale(Unit::Day, 2);
        assert_eq!(parse(DURATION, "P8DT6H", day2), Ok(825));
        assert_eq!(parse(DURATION, "-P1D", day2), Ok(-100));
        assert_eq!(parse(DURATION, "PT36H", scale(Unit::Hour, 0)), Ok(36));
        let femto = scale(Unit::Second, 15);
        assert_eq!(parse(DURATION, "PT0.000000000000001S", femto), Ok(1));
        assert_eq!(parse(DURATION, "PT9S", femto), Ok(9_000_000_000_000_000));
    }

    #[test]
    fn refusals_say_why() {
        let day0 = scale(Unit::Day, 0);
        let between = parse(DURATION, "PT1H", day0).unwrap_err();
        assert!(between.contains("between this node's ticks"), "{between}");
        let calendar = parse(DURATION, "P1Y", day0).unwrap_err();
        assert!(calendar.contains("never convert"), "{calendar}");
        let fixed = parse(DURATION, "P1D", scale(Unit::Year, 0)).unwrap_err();
        assert!(fixed.contains("never convert"), "{fixed}");
        let fraction = parse(DURATION, "P0.5Y", scale(Unit::Month, 0)).unwrap_err();
        assert!(fraction.contains("not an ISO 8601 duration"), "{fraction}");
        let shifted = parse(DURATION, "P1234567Y", scale(Unit::Year, -3)).unwrap_err();
        assert!(shifted.contains("as 'P1234.567Y'"), "{shifted}");
        let range = parse(DURATION, "PT10S", scale(Unit::Second, 15)).unwrap_err();
        assert!(range.contains("out of range"), "{range}");
    }

    #[test]
    fn calendar_values_read_to_ticks() {
        assert_eq!(parse(DURATION, "P1Y6M", scale(Unit::Month, 0)), Ok(18));
        assert_eq!(parse(DURATION, "P2Y", scale(Unit::Year, 0)), Ok(2));
        assert!(parse(DURATION, "P1Y6M", scale(Unit::Year, 0)).is_err());
        assert_eq!(
            parse(DURATION, "P1234000Y", scale(Unit::Year, -3)),
            Ok(1234)
        );
        // Past jiff's ±19,998 years, through the shift.
        assert_eq!(
            parse(DURATION, "P4500000000Y", scale(Unit::Year, -6)),
            Ok(4500)
        );
    }

    #[test]
    fn output_is_canonical_and_reads_back() {
        let cases = [
            (825, scale(Unit::Day, 2), "P8DT6H"),
            (36, scale(Unit::Hour, 0), "P1DT12H"),
            (-100, scale(Unit::Day, 2), "-P1D"),
            (0, scale(Unit::Second, 0), "PT0S"),
            (1, scale(Unit::Second, 15), "PT0.000000000000001S"),
            (1500, scale(Unit::Second, 3), "PT1.5S"),
            (18, scale(Unit::Month, 0), "P1Y6M"),
            (0, scale(Unit::Year, 0), "P0Y"),
            (1234, scale(Unit::Year, -3), "P1234000Y"),
        ];
        for (ticks, scale, iso) in cases {
            assert_eq!(format(ticks, scale), iso, "{ticks} on {scale:?}");
            assert_eq!(parse(DURATION, iso, scale), Ok(ticks), "{iso} on {scale:?}");
        }
    }

    #[test]
    fn configs_are_read_and_their_scale_is_fixed() {
        let day = json!({"unit": "day", "precision": 2});
        assert_eq!(
            config(DURATION, Some(&day)).unwrap().scale,
            scale(Unit::Day, 2)
        );
        assert!(config(DURATION, None).unwrap_err().contains("needs a unit"));
        assert!(config(DURATION, Some(&json!({"unit": "year", "precision": 1}))).is_err());
        assert!(config(DURATION, Some(&json!({"unit": "day", "epochDefault": "x"}))).is_err());
        assert!(config(
            RELATIVE_TIME,
            Some(&json!({"unit": "day", "epochDefault": "x"}))
        )
        .is_ok());

        assert!(check_node_config(DURATION, None, &day).is_ok());
        let labelled = json!({"unit": "day", "precision": 2, "label": "at sea"});
        assert!(check_node_config(DURATION, Some(&day), &labelled).is_ok());
        let finer = json!({"unit": "day", "precision": 3});
        assert!(check_node_config(DURATION, Some(&day), &finer)
            .unwrap_err()
            .contains("fixed once set"));
        let from = |e: &str| json!({"unit": "day", "epochDefault": e});
        assert!(check_node_config(RELATIVE_TIME, Some(&from("voyage")), &from("return")).is_err());
    }

    #[test]
    fn no_value_is_ordered_with_no_keys() {
        // A host classifies a field by a null value's spec, so both datatypes
        // answer with their class, config or not.
        for datatype in [DURATION, RELATIVE_TIME] {
            for config in [None, Some(json!({"unit": "day"}))] {
                assert_eq!(
                    index_spec(datatype, &Value::Null, config.as_ref()).unwrap(),
                    Some(ordered(Vec::new())),
                    "{datatype} {config:?}"
                );
            }
        }
    }

    #[test]
    fn relative_times_index_only_on_the_nodes_epoch() {
        let config = json!({"unit": "day", "epochDefault": "voyage"});
        let (tile, display) = coerce(RELATIVE_TIME, &json!("P7D"), Some(&config)).unwrap();
        assert_eq!(tile, json!({"ticks": 7}));
        assert_eq!(display, json!({"ticks": 7, "iso": "P7D"}));
        let spec = index_spec(RELATIVE_TIME, &tile, Some(&config))
            .unwrap()
            .unwrap();
        assert_eq!(spec.keys, ["7"]);

        // Its default epoch named is dropped; another is kept, and not indexed.
        let named = json!({"ticks": 7, "epoch": "voyage"});
        assert_eq!(
            coerce(RELATIVE_TIME, &named, Some(&config)).unwrap().0,
            json!({"ticks": 7})
        );
        let other = json!({"ticks": 7, "epoch": "return"});
        assert_eq!(
            coerce(RELATIVE_TIME, &other, Some(&config)).unwrap().0,
            other
        );
        assert_eq!(
            index_spec(RELATIVE_TIME, &other, Some(&config)).unwrap(),
            Some(ordered(Vec::new()))
        );

        let required = json!({"unit": "day", "epochRequired": true});
        assert!(coerce(RELATIVE_TIME, &json!("P7D"), Some(&required)).is_err());
        assert!(coerce(
            DURATION,
            &json!({"ticks": 1, "epoch": "x"}),
            Some(&json!({"unit": "day"}))
        )
        .is_err());
    }

    #[test]
    fn display_needs_the_config() {
        let config = json!({"unit": "hour"});
        assert_eq!(
            render_display(DURATION, &json!({"ticks": 36}), Some(&config)).unwrap(),
            Some("P1DT12H".to_string())
        );
        assert!(render_display(DURATION, &json!({"ticks": 36}), None).is_err());
        assert_eq!(render_display(DURATION, &Value::Null, None).unwrap(), None);
    }

    #[test]
    fn display_is_iso_unless_a_friendly_form_is_asked_for() {
        let shown = |display: Value, unit: &str, ticks: i64| {
            let config = json!({"unit": unit, "display": display});
            render_display(DURATION, &json!({"ticks": ticks}), Some(&config))
                .unwrap()
                .unwrap()
        };
        assert_eq!(shown(Value::Null, "second", 31104), "PT8H38M24S");
        assert_eq!(shown(json!("iso"), "second", 31104), "PT8H38M24S");
        assert_eq!(
            shown(json!("friendly:verbose"), "second", 31104),
            "8 hours 38 minutes 24 seconds"
        );
        assert_eq!(
            shown(json!("friendly:short"), "second", 31104),
            "8hrs 38mins 24secs"
        );
        let compact = json!("friendly:compact");
        let verbose = json!("friendly:verbose");
        assert_eq!(shown(compact.clone(), "second", 31104), "8h 38m 24s");
        assert_eq!(shown(verbose.clone(), "day", 1), "1 day");
        assert_eq!(shown(verbose.clone(), "month", 18), "1 year 6 months");
        // A sign, never "ago": a negative length is not a past time.
        assert_eq!(shown(compact, "second", -5400), "-1h 30m");
        // Beyond what jiff holds: the ISO form.
        assert_eq!(shown(verbose, "year", 1234000), "P1234000Y");
        let refused = |display: Value| {
            config(DURATION, Some(&json!({"unit": "day", "display": display}))).is_err()
        };
        assert!(refused(json!("friendly")));
        assert!(refused(json!(1)));
    }

    #[test]
    fn the_display_may_change_once_set() {
        let iso = json!({"unit": "day"});
        let friendly = json!({"unit": "day", "display": "friendly:short"});
        assert!(check_node_config(DURATION, Some(&iso), &friendly).is_ok());
        assert!(check_node_config(DURATION, Some(&friendly), &iso).is_ok());
    }
}
