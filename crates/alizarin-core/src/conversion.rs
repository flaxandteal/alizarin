//! Conversions for realignment's `Convert` rule (`notes/realign-design.md`,
//! "Conversions"). A conversion is named for the datatype pair it converts
//! and versioned (`number-to-string@1`); given a value and its stated
//! parameters, it has one correct answer, or none: a value it can't convert
//! is undecided, for the caller to settle by an exception. Parameters have no
//! defaults, and nothing is taken from the environment (no current
//! language). A change of behaviour is a new version.
//!
//! Values are tile data, as Arches stores them.

use serde_json::{json, Map, Value};

/// One conversion in the catalogue: its name, the datatypes it goes between,
/// and the parameters it requires
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConversionSpec {
    pub name: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    pub params: &'static [&'static str],
}

const fn spec(
    name: &'static str,
    from: &'static str,
    to: &'static str,
    params: &'static [&'static str],
) -> ConversionSpec {
    ConversionSpec {
        name,
        from,
        to,
        params,
    }
}

const TEXT: &[&str] = &["language", "direction"];
const NUMBER_TO_TEXT: &[&str] = &["decimals", "decimal_mark", "language", "direction"];
const NUMBER_TO_PLAIN: &[&str] = &["decimals", "decimal_mark"];
const TEXT_TO_NUMBER: &[&str] = &["language", "decimal_mark"];
const PLAIN_TO_NUMBER: &[&str] = &["decimal_mark"];

/// The conversions core offers
pub const CATALOGUE: &[ConversionSpec] = &[
    // One and a list of one
    spec("concept-to-concept-list@1", "concept", "concept-list", &[]),
    spec("concept-list-to-concept@1", "concept-list", "concept", &[]),
    spec(
        "domain-value-to-domain-value-list@1",
        "domain-value",
        "domain-value-list",
        &[],
    ),
    spec(
        "domain-value-list-to-domain-value@1",
        "domain-value-list",
        "domain-value",
        &[],
    ),
    spec(
        "resource-instance-to-resource-instance-list@1",
        "resource-instance",
        "resource-instance-list",
        &[],
    ),
    spec(
        "resource-instance-list-to-resource-instance@1",
        "resource-instance-list",
        "resource-instance",
        &[],
    ),
    // Localised and plain text, in a stated language
    spec(
        "string-to-non-localized-string@1",
        "string",
        "non-localized-string",
        &["language"],
    ),
    spec(
        "non-localized-string-to-string@1",
        "non-localized-string",
        "string",
        TEXT,
    ),
    // A calendar date and EDTF
    spec("date-to-edtf@1", "date", "edtf", &[]),
    spec("edtf-to-date@1", "edtf", "date", &[]),
    // A number and text, in a stated format
    spec("number-to-string@1", "number", "string", NUMBER_TO_TEXT),
    spec(
        "number-to-non-localized-string@1",
        "number",
        "non-localized-string",
        NUMBER_TO_PLAIN,
    ),
    spec("string-to-number@1", "string", "number", TEXT_TO_NUMBER),
    spec(
        "non-localized-string-to-number@1",
        "non-localized-string",
        "number",
        PLAIN_TO_NUMBER,
    ),
];

/// The catalogue's conversion of that name
pub fn find_conversion(name: &str) -> Option<&'static ConversionSpec> {
    CATALOGUE.iter().find(|c| c.name == name)
}

/// Check `params` against the conversion `name`: it must exist, and every
/// parameter it requires be given (and well formed), and no other
pub fn check_conversion(
    name: &str,
    params: &Map<String, Value>,
) -> Result<&'static ConversionSpec, String> {
    let spec = find_conversion(name).ok_or_else(|| format!("no conversion {name}"))?;
    for required in spec.params {
        if !params.contains_key(*required) {
            return Err(format!("conversion {name} needs the parameter {required}"));
        }
    }
    if let Some(other) = params.keys().find(|k| !spec.params.contains(&k.as_str())) {
        return Err(format!("conversion {name} takes no parameter {other}"));
    }
    if spec.params.contains(&"decimals") {
        decimals(params)?;
    }
    if spec.params.contains(&"decimal_mark") {
        decimal_mark(params)?;
    }
    for text in ["language", "direction"] {
        if spec.params.contains(&text) {
            string_param(params, text)?;
        }
    }
    if spec.params.contains(&"direction") {
        let direction = string_param(params, "direction")?;
        if direction != "ltr" && direction != "rtl" {
            return Err(format!("direction is ltr or rtl, not {direction}"));
        }
    }
    Ok(spec)
}

fn string_param<'a>(params: &'a Map<String, Value>, name: &str) -> Result<&'a str, String> {
    params
        .get(name)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("parameter {name} is a non-empty string"))
}

fn decimals(params: &Map<String, Value>) -> Result<usize, String> {
    params
        .get("decimals")
        .and_then(Value::as_u64)
        .filter(|d| *d <= 20)
        .map(|d| d as usize)
        .ok_or_else(|| "parameter decimals is a whole number from 0 to 20".to_string())
}

fn decimal_mark(params: &Map<String, Value>) -> Result<char, String> {
    match params.get("decimal_mark").and_then(Value::as_str) {
        Some(".") => Ok('.'),
        Some(",") => Ok(','),
        _ => Err("parameter decimal_mark is \".\" or \",\"".to_string()),
    }
}

/// Convert one non-null value by the conversion `name` with `params` (checked
/// by [`check_conversion`]). An error is a value this conversion has no answer
/// for: undecided.
pub fn convert(name: &str, params: &Map<String, Value>, value: &Value) -> Result<Value, String> {
    let spec = check_conversion(name, params)?;
    match (spec.from, spec.to) {
        ("concept" | "domain-value", _) => match value {
            Value::String(_) => Ok(json!([value])),
            _ => Err(format!("{value} is not a {} value", spec.from)),
        },
        ("concept-list" | "domain-value-list", _) => match value.as_array().map(Vec::as_slice) {
            Some([]) => Ok(Value::Null),
            Some([one @ Value::String(_)]) => Ok(one.clone()),
            Some(many) if many.len() > 1 => Err(format!(
                "{value} has {} entries, and a {} holds one",
                many.len(),
                spec.to
            )),
            _ => Err(format!("{value} is not a {} value", spec.from)),
        },
        // Arches stores one resource instance as a list of one
        ("resource-instance", _) => match value.as_array() {
            Some(links) if links.len() <= 1 => Ok(value.clone()),
            _ => Err(format!("{value} is not a resource-instance value")),
        },
        ("resource-instance-list", _) => match value.as_array() {
            Some(links) if links.is_empty() => Ok(Value::Null),
            Some(links) if links.len() == 1 => Ok(value.clone()),
            Some(links) => Err(format!(
                "{value} has {} entries, and a resource-instance holds one",
                links.len()
            )),
            None => Err(format!("{value} is not a resource-instance-list value")),
        },
        ("string", "non-localized-string") => {
            text_in(value, string_param(params, "language")?).map(Value::String)
        }
        ("non-localized-string", "string") => match value {
            Value::String(s) => Ok(localised(s, params)?),
            _ => Err(format!("{value} is not a non-localized-string value")),
        },
        ("date", _) | ("edtf", _) => match value.as_str() {
            Some(s) if is_calendar_date(s) => Ok(value.clone()),
            _ => Err(format!(
                "{value} is not a calendar date (YYYY-MM-DD), which a date and EDTF level 0 share"
            )),
        },
        ("number", to) => {
            let n = value
                .as_f64()
                .ok_or_else(|| format!("{value} is not a number"))?;
            let text = format!("{n:.*}", decimals(params)?);
            let text = match decimal_mark(params)? {
                '.' => text,
                mark => text.replace('.', &mark.to_string()),
            };
            if to == "string" {
                localised(&text, params)
            } else {
                Ok(Value::String(text))
            }
        }
        (from, "number") => {
            let text = if from == "string" {
                text_in(value, string_param(params, "language")?)?
            } else {
                value
                    .as_str()
                    .ok_or_else(|| format!("{value} is not a non-localized-string value"))?
                    .to_string()
            };
            number(&text, decimal_mark(params)?)
        }
        _ => Err(format!("conversion {name} has no implementation")),
    }
}

/// The text of a localised string in `language`
fn text_in(value: &Value, language: &str) -> Result<String, String> {
    let object = value
        .as_object()
        .ok_or_else(|| format!("{value} is not a string value"))?;
    match object.get(language) {
        Some(Value::Object(entry)) => entry
            .get("value")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| format!("{value} has no text in {language}")),
        _ => Err(format!("{value} has no text in {language}")),
    }
}

/// A localised string of `text` in the stated language and direction
fn localised(text: &str, params: &Map<String, Value>) -> Result<Value, String> {
    let language = string_param(params, "language")?;
    let direction = string_param(params, "direction")?;
    Ok(json!({ language: { "value": text, "direction": direction } }))
}

/// `YYYY-MM-DD`, a real day
fn is_calendar_date(s: &str) -> bool {
    s.len() == 10 && chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

/// A number written plainly: an optional `-`, digits, and optionally the
/// decimal mark and digits. No grouping, exponent or spaces.
fn number(text: &str, mark: char) -> Result<Value, String> {
    let undecided =
        || format!("{text:?} is not a number written plainly with {mark:?} as its decimal mark");
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = match digits.split_once(mark) {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (digits, None),
    };
    let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(whole) || fraction.is_some_and(|f| !all_digits(f)) {
        return Err(undecided());
    }
    match fraction {
        None => text
            .parse::<i64>()
            .map(Value::from)
            .map_err(|_| undecided()),
        Some(_) => text
            .replace(mark, ".")
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .ok_or_else(undecided),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn every_conversion_in_the_catalogue_is_implemented() {
        for spec in CATALOGUE {
            let p: Map<String, Value> = spec
                .params
                .iter()
                .map(|k| {
                    let v = match *k {
                        "decimals" => json!(1),
                        "decimal_mark" => json!("."),
                        "language" => json!("en"),
                        _ => json!("ltr"),
                    };
                    (k.to_string(), v)
                })
                .collect();
            let result = convert(spec.name, &p, &json!(null));
            assert!(
                result.is_err_and(|e| !e.contains("no implementation")),
                "{}",
                spec.name
            );
        }
    }

    #[test]
    fn parameters_are_required_and_checked() {
        assert!(check_conversion(
            "number-to-non-localized-string@1",
            &params(json!({"decimals": 2}))
        )
        .is_err());
        assert!(check_conversion(
            "number-to-non-localized-string@1",
            &params(json!({"decimals": 2, "decimal_mark": ".", "language": "en"}))
        )
        .is_err());
        assert!(check_conversion("date-to-edtf@1", &Map::new()).is_ok());
        assert!(check_conversion("date-to-edtf@2", &Map::new()).is_err());
    }

    #[test]
    fn numbers_and_text_in_a_stated_format() {
        let p = params(json!({"decimals": 2, "decimal_mark": ","}));
        assert_eq!(
            convert("number-to-non-localized-string@1", &p, &json!(12.3456)).unwrap(),
            json!("12,35")
        );
        let p = params(json!({"decimal_mark": ","}));
        assert_eq!(
            convert("non-localized-string-to-number@1", &p, &json!("-12,5")).unwrap(),
            json!(-12.5)
        );
        assert_eq!(
            convert("non-localized-string-to-number@1", &p, &json!("40")).unwrap(),
            json!(40)
        );
        assert!(convert(
            "non-localized-string-to-number@1",
            &p,
            &json!("about forty")
        )
        .is_err());
        assert!(convert("non-localized-string-to-number@1", &p, &json!("1.000,5")).is_err());
        let p = params(json!({"language": "ga", "decimal_mark": "."}));
        assert_eq!(
            convert(
                "string-to-number@1",
                &p,
                &json!({"ga": {"value": "7", "direction": "ltr"}})
            )
            .unwrap(),
            json!(7)
        );
        assert!(convert(
            "string-to-number@1",
            &p,
            &json!({"en": {"value": "7", "direction": "ltr"}})
        )
        .is_err());
    }

    #[test]
    fn a_list_of_one_and_one() {
        let none = Map::new();
        assert_eq!(
            convert("concept-to-concept-list@1", &none, &json!("c1")).unwrap(),
            json!(["c1"])
        );
        assert_eq!(
            convert("concept-list-to-concept@1", &none, &json!(["c1"])).unwrap(),
            json!("c1")
        );
        assert_eq!(
            convert("concept-list-to-concept@1", &none, &json!([])).unwrap(),
            json!(null)
        );
        assert!(convert("concept-list-to-concept@1", &none, &json!(["c1", "c2"])).is_err());
        let link = json!([{"resourceId": "r"}]);
        assert_eq!(
            convert(
                "resource-instance-list-to-resource-instance@1",
                &none,
                &link
            )
            .unwrap(),
            link
        );
    }

    #[test]
    fn dates_and_edtf_share_calendar_dates_only() {
        let none = Map::new();
        assert_eq!(
            convert("edtf-to-date@1", &none, &json!("1850-05-01")).unwrap(),
            json!("1850-05-01")
        );
        assert!(convert("edtf-to-date@1", &none, &json!("1850~")).is_err());
        assert!(convert("edtf-to-date@1", &none, &json!("1850-02-30")).is_err());
        assert_eq!(
            convert("date-to-edtf@1", &none, &json!("2026-12-12")).unwrap(),
            json!("2026-12-12")
        );
    }

    #[test]
    fn localised_and_plain_text_in_a_stated_language() {
        let ga = params(json!({"language": "ga"}));
        let both = json!({"en": {"value": "Fort", "direction": "ltr"}, "ga": {"value": "Ráth", "direction": "ltr"}});
        assert_eq!(
            convert("string-to-non-localized-string@1", &ga, &both).unwrap(),
            json!("Ráth")
        );
        let fr = params(json!({"language": "fr"}));
        assert!(convert("string-to-non-localized-string@1", &fr, &both).is_err());
        let p = params(json!({"language": "ar", "direction": "rtl"}));
        assert_eq!(
            convert("non-localized-string-to-string@1", &p, &json!("قلعة")).unwrap(),
            json!({"ar": {"value": "قلعة", "direction": "rtl"}})
        );
    }
}
