//! The price table of `transcript --cost` (ADR 0004, amendment of
//! 2026-11-25), and the reader of a prices file.
//!
//! A price is a list price in USD for 1 million tokens. A row of the table of
//! the release comes only from the public price page of the vendor. The change
//! that adds a row also records the date of the read and the address of that
//! page. A model with no row has no price.

use std::collections::BTreeMap;

/// The rates of one model, in USD for 1 million tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    pub input: f64,
    pub output: f64,
    pub write_5m: f64,
    pub write_1h: f64,
    pub read: f64,
}

/// Where the prices come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    BuiltIn,
    File,
}

/// The date of `ROWS`, as `YYYY-MM-DD`: the day of the read of `PAGE`. The
/// page shows no date of its own.
const DATE: &str = "2026-11-25";

/// The public price page that `ROWS` comes from.
#[allow(dead_code)] // ADR 0004: the table has the address of its source.
const PAGE: &str = "https://platform.claude.com/docs/en/about-claude/pricing";

const fn row(input: f64, output: f64, write_5m: f64, write_1h: f64, read: f64) -> Rates {
    Rates {
        input,
        output,
        write_5m,
        write_1h,
        read,
    }
}

/// The table of the release: model id and rates. The page has a higher price
/// for a prompt of `claude-haiku-5-5` above 100,000 tokens. The table has the
/// lower price only, because it has no tiers (design 0.8.1, item 21).
const ROWS: &[(&str, Rates)] = &[
    ("claude-fable-5-2", row(8.0, 40.0, 10.0, 16.0, 0.20)),
    ("claude-opus-5-5", row(4.0, 20.0, 5.0, 8.0, 0.20)),
    ("claude-sonnet-5-5", row(2.0, 10.0, 2.50, 4.0, 0.10)),
    ("claude-haiku-5-5", row(0.10, 0.50, 0.125, 0.20, 0.01)),
];

/// The largest rate that a prices file can give, in USD for 1 million tokens:
/// 1 USD for each token.
const MAX_RATE: f64 = 1_000_000.0;

/// The prices that a report uses.
#[derive(Clone, Debug, PartialEq)]
pub struct Prices {
    pub source: Source,
    /// The date of the table of the release, or the key `date` of a file.
    /// `None`: a file with no key `date`.
    pub date: Option<String>,
    rows: BTreeMap<String, Rates>,
}

impl Prices {
    /// The table of the release.
    pub fn built_in() -> Prices {
        Prices {
            source: Source::BuiltIn,
            date: Some(DATE.to_string()),
            rows: ROWS.iter().map(|(m, r)| (m.to_string(), *r)).collect(),
        }
    }

    /// Reads a prices file. Each of its rows replaces the row of the release
    /// for the same model. The other rows of the release stay. An error names
    /// the key that is not valid.
    pub fn read(text: &str) -> Result<Prices, String> {
        Prices::read_over(Prices::built_in(), text)
    }

    fn read_over(base: Prices, text: &str) -> Result<Prices, String> {
        let table: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| format!("not valid TOML: {}", e.to_string().trim()))?;
        let mut prices = Prices {
            source: Source::File,
            date: None,
            rows: base.rows,
        };
        for (key, value) in &table {
            match value {
                _ if key == "date" => prices.date = Some(date(value)?),
                toml::Value::Table(row) => {
                    if !crate::transcript::is_model_id(key) {
                        return Err(format!("`{key}` is not a model id"));
                    }
                    prices.rows.insert(key.clone(), rates(key, row)?);
                }
                _ => return Err(format!("unknown key `{key}`")),
            }
        }
        Ok(prices)
    }

    pub fn rates(&self, model: &str) -> Option<&Rates> {
        self.rows.get(model)
    }
}

/// The keys of the table of a model, in the order of the fields of `Rates`.
const KEYS: [&str; 5] = [
    "input",
    "output",
    "cache-write-5m",
    "cache-write-1h",
    "cache-read",
];

fn rates(model: &str, row: &toml::Table) -> Result<Rates, String> {
    if let Some(k) = row.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(format!("unknown key `{model}.{k}`"));
    }
    let rate = |key: &str| {
        let v = match row.get(key) {
            Some(toml::Value::Float(v)) => *v,
            Some(toml::Value::Integer(v)) => *v as f64,
            None => return Err(format!("`{model}.{key}` is missing")),
            Some(_) => f64::NAN,
        };
        if (0.0..=MAX_RATE).contains(&v) {
            Ok(v)
        } else {
            Err(format!(
                "`{model}.{key}` must be a number from 0 to {MAX_RATE}"
            ))
        }
    };
    let [input, output, write_5m, write_1h, read] = KEYS;
    Ok(Rates {
        input: rate(input)?,
        output: rate(output)?,
        write_5m: rate(write_5m)?,
        write_1h: rate(write_1h)?,
        read: rate(read)?,
    })
}

/// The key `date`: a string or a TOML date of the form `YYYY-MM-DD` that
/// names a day of the calendar. The report prints it, so no other text passes.
fn date(value: &toml::Value) -> Result<String, String> {
    let s = match value {
        toml::Value::String(s) => s.clone(),
        toml::Value::Datetime(d) => d.to_string(),
        _ => String::new(),
    };
    let form = s.len() == 10
        && s.bytes().enumerate().all(|(i, c)| match i {
            4 | 7 => c == b'-',
            _ => c.is_ascii_digit(),
        });
    if form && is_day(&s) {
        Ok(s)
    } else {
        Err("`date` must be a date of the form YYYY-MM-DD".into())
    }
}

/// True if a text of the form `YYYY-MM-DD` names a day of the Gregorian
/// calendar.
fn is_day(s: &str) -> bool {
    let part = |from: usize, to: usize| s[from..to].parse().unwrap_or(0u32);
    let (year, month, day) = (part(0, 4), part(5, 7), part(8, 10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    (1..=days).contains(&day)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up table: the values are not prices.
    fn base() -> Prices {
        let r = Rates {
            input: 9.0,
            output: 9.0,
            write_5m: 9.0,
            write_1h: 9.0,
            read: 9.0,
        };
        Prices {
            source: Source::BuiltIn,
            date: Some("2000-01-01".into()),
            rows: [("model-x".to_string(), r), ("model-y".to_string(), r)].into(),
        }
    }

    const ROW: &str =
        "input = 1.0\noutput = 5\ncache-write-5m = 1.25\ncache-write-1h = 2.0\ncache-read = 0.1\n";

    #[test]
    fn the_table_of_the_release_has_a_date_an_address_and_a_row_for_each_model() {
        let p = Prices::built_in();
        assert_eq!(p.source, Source::BuiltIn);
        assert_eq!(p.date.as_deref(), Some("2026-11-25"));
        assert_eq!(
            PAGE,
            "https://platform.claude.com/docs/en/about-claude/pricing"
        );
        // Input, output, 5-minute write, 1-hour write, cache read.
        let want = [
            ("fable", [8.0, 40.0, 10.0, 16.0, 0.20]),
            ("opus", [4.0, 20.0, 5.0, 8.0, 0.20]),
            ("sonnet", [2.0, 10.0, 2.50, 4.0, 0.10]),
            ("haiku", [0.10, 0.50, 0.125, 0.20, 0.01]),
        ];
        for (alias, [input, output, write_5m, write_1h, read]) in want {
            let id = crate::harness::model_id(alias).unwrap();
            let rates = Rates {
                input,
                output,
                write_5m,
                write_1h,
                read,
            };
            assert_eq!(p.rates(&id), Some(&rates), "{id}");
        }
        assert_eq!(p.rows.len(), want.len());
    }

    #[test]
    fn a_file_replaces_the_rows_of_its_models() {
        let text = format!("# values\n[model-x]\n{ROW}\n[\"vendor.model-v1:0\"]\n{ROW}");
        let p = Prices::read_over(base(), &text).unwrap();
        let want = Rates {
            input: 1.0,
            output: 5.0,
            write_5m: 1.25,
            write_1h: 2.0,
            read: 0.1,
        };
        assert_eq!(p.rates("model-x"), Some(&want));
        assert_eq!(p.rates("vendor.model-v1:0"), Some(&want));
        assert_eq!(p.rates("model-y"), base().rates("model-y"));
        assert_eq!(p.rates("model-z"), None);
        assert_eq!(p.source, Source::File);
        // The date of the release is not the date of the file.
        assert_eq!(p.date, None);
    }

    #[test]
    fn a_file_can_give_its_date() {
        for line in ["date = \"2026-01-31\"", "date = 2026-01-31"] {
            let p = Prices::read_over(base(), &format!("{line}\n[model-x]\n{ROW}")).unwrap();
            assert_eq!(p.date.as_deref(), Some("2026-01-31"), "{line}");
        }
    }

    #[test]
    fn a_date_must_be_a_day_of_the_calendar() {
        let read = |date: &str| Prices::read_over(base(), &format!("date = {date}\n"));
        for day in [
            "2026-01-31",
            "2026-04-30",
            "2026-02-28",
            "2024-02-29",
            "2000-02-29",
        ] {
            for line in [format!("\"{day}\""), day.to_string()] {
                assert!(read(&line).is_ok(), "{line}");
            }
        }
        for day in [
            "2026-02-30",
            "2025-02-29",
            "2100-02-29",
            "2026-04-31",
            "2026-00-10",
            "2026-13-01",
            "2026-01-00",
            "9999-99-99",
        ] {
            for line in [format!("\"{day}\""), day.to_string()] {
                let err = read(&line).expect_err(&line);
                assert!(err.contains("date"), "{line}: {err}");
            }
        }
    }

    #[test]
    fn a_bad_file_is_an_error_that_names_the_key() {
        let row = |from: &str, to: &str| format!("[model-x]\n{}", ROW.replace(from, to));
        let cases = [
            (format!("[model-x]\n{ROW}speed = 1\n"), "`model-x.speed`"),
            (row("cache-read = 0.1\n", ""), "`model-x.cache-read`"),
            (row("input = 1.0", "input = -1.0"), "`model-x.input`"),
            (row("input = 1.0", "input = nan"), "`model-x.input`"),
            (row("input = 1.0", "input = inf"), "`model-x.input`"),
            (row("output = 5", "output = \"5\""), "`model-x.output`"),
            (format!("[Model-X]\n{ROW}"), "`Model-X`"),
            (format!("[\"a model\"]\n{ROW}"), "`a model`"),
            (format!("version = 1\n[model-x]\n{ROW}"), "`version`"),
            ("date = \"yesterday\"\n".into(), "`date`"),
            ("date = 1\n".into(), "`date`"),
            ("[model-x\n".into(), "TOML"),
        ];
        for (text, key) in cases {
            let err = Prices::read_over(base(), &text).expect_err(&text);
            assert!(err.contains(key), "{text:?}: {err}");
        }
    }
}
