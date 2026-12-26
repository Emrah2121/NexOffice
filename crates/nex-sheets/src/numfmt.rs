//! Shows values through number format codes such as `#,##0.00;[Red]-#,##0.00`.

use crate::date;
use crate::value::{Value, general};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shown {
    pub text: String,
    /// `#rrggbb` from a code such as `[Red]`.
    pub color: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Part {
    Literal(String),
    /// `0`, `#` or `?`.
    Digit(char),
    Point,
    Percent,
    Exponent(char),
    General,
    Text,
    Slash,
    /// A run of one date letter, such as `yyyy`.
    Date(char, usize),
    /// `[h]`, `[mm]` or `[s]`.
    Elapsed(char, usize),
    HalfDay(bool),
    /// `.0` after seconds.
    Fraction(usize),
}

#[derive(Debug, Default, Clone)]
pub(crate) struct Section {
    pub parts: Vec<Part>,
    color: Option<&'static str>,
    condition: Option<(String, f64)>,
    pub grouping: bool,
    /// Trailing commas, each dividing by a thousand.
    scale: i32,
    pub is_date: bool,
}

fn color_of(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "red" => "#ff0000",
        "blue" => "#0000ff",
        "green" => "#008000",
        "black" => "#000000",
        "white" => "#ffffff",
        "yellow" => "#b8a000",
        "magenta" => "#ff00ff",
        "cyan" => "#00a0a0",
        _ => return None,
    })
}

fn sections(code: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let (mut quoted, mut escaped, mut bracket) = (false, false, false);
    for c in code.chars() {
        let last = out.len() - 1;
        if escaped {
            escaped = false;
        } else if c == '"' && !bracket {
            quoted = !quoted;
        } else if c == '\\' && !quoted {
            escaped = true;
        } else if c == '[' && !quoted {
            bracket = true;
        } else if c == ']' {
            bracket = false;
        } else if c == ';' && !quoted && !bracket {
            out.push(String::new());
            continue;
        }
        out[last].push(c);
    }
    out
}

fn parse_section(code: &str) -> Section {
    let mut s = Section::default();
    let chars: Vec<char> = code.chars().collect();
    let mut i = 0;
    let literal = |s: &mut Section, text: &str| {
        if let Some(Part::Literal(l)) = s.parts.last_mut() {
            l.push_str(text);
        } else {
            s.parts.push(Part::Literal(text.into()));
        }
    };
    let rest_is = |i: usize, word: &str| {
        chars[i..]
            .iter()
            .take(word.len())
            .collect::<String>()
            .eq_ignore_ascii_case(word)
    };
    while i < chars.len() {
        let c = chars[i];
        match c {
            '"' => {
                let end = chars[i + 1..]
                    .iter()
                    .position(|c| *c == '"')
                    .map_or(chars.len(), |p| i + 1 + p);
                literal(&mut s, &chars[i + 1..end].iter().collect::<String>());
                i = end;
            }
            '\\' => {
                i += 1;
                if let Some(c) = chars.get(i) {
                    literal(&mut s, &c.to_string());
                }
            }
            // `_x` leaves the width of x; `*x` fills the cell, which one space stands for.
            '_' => {
                literal(&mut s, " ");
                i += 1;
            }
            '*' => i += 1,
            '[' => {
                let end = chars[i..]
                    .iter()
                    .position(|c| *c == ']')
                    .map_or(chars.len(), |p| i + p);
                let inner: String = chars[i + 1..end.max(i + 1)].iter().collect();
                let first = inner.chars().next().unwrap_or(' ').to_ascii_lowercase();
                if let Some(color) = color_of(&inner) {
                    s.color = Some(color);
                } else if let Some(currency) = inner.strip_prefix('$') {
                    literal(&mut s, currency.split('-').next().unwrap_or_default());
                } else if matches!(first, '<' | '>' | '=') {
                    let split = inner
                        .find(|c: char| !matches!(c, '<' | '>' | '='))
                        .unwrap_or(inner.len());
                    if let Ok(n) = inner[split..].trim().parse() {
                        s.condition = Some((inner[..split].to_owned(), n));
                    }
                } else if matches!(first, 'h' | 'm' | 's')
                    && inner.chars().all(|c| c.eq_ignore_ascii_case(&first))
                {
                    s.parts.push(Part::Elapsed(first, inner.len()));
                    s.is_date = true;
                }
                i = end;
            }
            '0' | '#' | '?' => {
                let after_seconds = matches!(s.parts.last(), Some(Part::Point))
                    && matches!(
                        s.parts.iter().rev().nth(1),
                        Some(Part::Date('s', _) | Part::Elapsed('s', _))
                    );
                if after_seconds && c == '0' {
                    let count = chars[i..].iter().take_while(|c| **c == '0').count();
                    s.parts.pop();
                    s.parts.push(Part::Fraction(count));
                    i += count - 1;
                } else {
                    s.parts.push(Part::Digit(c));
                }
            }
            ',' => {
                let digit_before = matches!(s.parts.last(), Some(Part::Digit(_)));
                let digit_after = chars[i + 1..]
                    .iter()
                    .find(|c| **c != ',')
                    .is_some_and(|c| matches!(c, '0' | '#' | '?'));
                if digit_before && digit_after {
                    s.grouping = true;
                } else if s.parts.iter().any(|p| matches!(p, Part::Digit(_))) && !s.is_date {
                    s.scale += 1;
                } else {
                    literal(&mut s, ",");
                }
            }
            '.' => {
                let digits = chars
                    .get(i + 1)
                    .is_some_and(|c| matches!(c, '0' | '#' | '?'));
                let after = matches!(s.parts.last(), Some(Part::Digit(_)));
                if digits || after {
                    s.parts.push(Part::Point);
                } else {
                    literal(&mut s, ".");
                }
            }
            '%' => s.parts.push(Part::Percent),
            '@' => s.parts.push(Part::Text),
            '/' if s.is_date => literal(&mut s, "/"),
            '/' => s.parts.push(Part::Slash),
            'E' | 'e' if matches!(chars.get(i + 1), Some('+' | '-')) => {
                s.parts.push(Part::Exponent(chars[i + 1]));
                i += 1;
            }
            'G' | 'g' if rest_is(i, "general") => {
                s.parts.push(Part::General);
                i += 6;
            }
            'A' | 'a' if rest_is(i, "am/pm") => {
                s.parts.push(Part::HalfDay(true));
                s.is_date = true;
                i += 4;
            }
            'A' | 'a' if rest_is(i, "a/p") => {
                s.parts.push(Part::HalfDay(false));
                s.is_date = true;
                i += 2;
            }
            'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' => {
                let lower = c.to_ascii_lowercase();
                let count = chars[i..]
                    .iter()
                    .take_while(|c| c.eq_ignore_ascii_case(&lower))
                    .count();
                // Dates written with `/` before the first letter was seen.
                s.parts.push(Part::Date(lower, count));
                s.is_date = true;
                i += count - 1;
            }
            _ => literal(&mut s, &c.to_string()),
        }
        i += 1;
    }
    if s.is_date {
        fix_minutes(&mut s.parts);
        for part in &mut s.parts {
            if *part == Part::Slash {
                *part = Part::Literal("/".into());
            }
        }
    }
    s
}

/// `m` means minutes next to hours or seconds. Minutes are stored as the letter `n`.
fn fix_minutes(parts: &mut [Part]) {
    let units: Vec<(usize, char)> = parts
        .iter()
        .enumerate()
        .filter_map(|(i, p)| match p {
            Part::Date(c, _) | Part::Elapsed(c, _) => Some((i, *c)),
            _ => None,
        })
        .collect();
    for (k, (i, c)) in units.iter().enumerate() {
        let after_hour = k > 0 && units[k - 1].1 == 'h';
        let before_second = units.get(k + 1).is_some_and(|u| u.1 == 's');
        if *c == 'm'
            && (after_hour || before_second)
            && let Part::Date(letter, _) = &mut parts[*i]
        {
            *letter = 'n';
        }
    }
}

pub(crate) fn first_section(code: &str) -> Section {
    parse_section(sections(code).first().map_or("", String::as_str))
}

/// Whether numbers in this format are dates or times.
pub fn is_date(code: &str) -> bool {
    sections(code)
        .first()
        .is_some_and(|s| parse_section(s).is_date)
}

pub fn format(value: &Value, code: &str, date1904: bool) -> Shown {
    let number = match value {
        Value::Empty => return Shown::default(),
        Value::Bool(b) => {
            return Shown {
                text: if *b { "TRUE" } else { "FALSE" }.into(),
                color: None,
            };
        }
        Value::Error(e) => {
            return Shown {
                text: e.as_str().into(),
                color: None,
            };
        }
        Value::Text(t) => {
            if !code.contains('@') && !code.contains(';') {
                return Shown {
                    text: t.to_string(),
                    color: None,
                };
            }
            let all = sections(code);
            let section = match all.len() {
                4.. => Some(parse_section(&all[3])),
                _ => all
                    .last()
                    .map(|s| parse_section(s))
                    .filter(|s| s.parts.contains(&Part::Text)),
            };
            return match section {
                None => Shown {
                    text: t.to_string(),
                    color: None,
                },
                Some(s) => Shown {
                    text: s
                        .parts
                        .iter()
                        .map(|p| match p {
                            Part::Literal(l) => l.as_str(),
                            Part::Text => t,
                            _ => "",
                        })
                        .collect(),
                    color: s.color,
                },
            };
        }
        Value::Number(n) => *n,
    };
    if code.is_empty() || code.eq_ignore_ascii_case("general") || code == "@" {
        return Shown {
            text: general(number),
            color: None,
        };
    }
    let all: Vec<Section> = sections(code)
        .iter()
        .take(4)
        .map(|s| parse_section(s))
        .collect();
    let (section, magnitude) = choose(&all, number);
    let color = section.color;
    if section.is_date {
        let serial = number + if date1904 { date::SHIFT_1904 } else { 0.0 };
        let text = if (0.0..2_958_466.0).contains(&serial) {
            show_date(section, serial)
        } else {
            "########".into()
        };
        return Shown { text, color };
    }
    Shown {
        text: show_number(section, magnitude),
        color,
    }
}

fn choose(all: &[Section], n: f64) -> (&Section, f64) {
    if all.iter().any(|s| s.condition.is_some()) {
        for (i, s) in all.iter().enumerate() {
            let hit = match &s.condition {
                Some((op, limit)) => match op.as_str() {
                    "<" => n < *limit,
                    "<=" => n <= *limit,
                    ">" => n > *limit,
                    ">=" => n >= *limit,
                    "=" => n == *limit,
                    _ => n != *limit,
                },
                None => i + 1 == all.len().min(3) || (i == 1 && n < 0.0),
            };
            if hit {
                return (s, n);
            }
        }
        return (&all[0], n);
    }
    match all.len() {
        1 => (&all[0], n),
        // The section for negative numbers writes its own sign.
        2 => {
            if n < 0.0 {
                (&all[1], -n)
            } else {
                (&all[0], n)
            }
        }
        _ if n > 0.0 => (&all[0], n),
        _ if n < 0.0 => (&all[1], -n),
        _ => (&all[2], 0.0),
    }
}

fn show_number(s: &Section, n: f64) -> String {
    if s.parts.is_empty() {
        return String::new();
    }
    let percent = s.parts.iter().filter(|p| **p == Part::Percent).count() as i32;
    // Shifting the decimal text keeps 0.07 at 7% instead of 7.000000000000001%.
    let scaled: f64 = format!("{:e}", n.abs())
        .split_once('e')
        .and_then(|(m, e)| {
            Some(format!(
                "{m}e{}",
                e.parse::<i32>().ok()? + percent * 2 - s.scale * 3
            ))
        })
        .and_then(|t| t.parse().ok())
        .unwrap_or(n.abs());
    if s.parts.contains(&Part::Slash) {
        return show_fraction(s, n, scaled);
    }
    let exponent_at = s.parts.iter().position(|p| matches!(p, Part::Exponent(_)));
    let mantissa_end = exponent_at.unwrap_or(s.parts.len());
    let point_at = s.parts[..mantissa_end]
        .iter()
        .position(|p| *p == Part::Point)
        .unwrap_or(mantissa_end);
    let digits = |range: &[Part]| range.iter().filter(|p| matches!(p, Part::Digit(_))).count();
    let whole_places = digits(&s.parts[..point_at]);
    let decimals = digits(&s.parts[point_at..mantissa_end]);

    let mut value = scaled;
    let mut exponent = 0i32;
    if exponent_at.is_some() && value > 0.0 {
        exponent = value.log10().floor() as i32;
        let group = whole_places.max(1) as i32;
        if group > 1 {
            exponent = exponent.div_euclid(group) * group;
        }
        value /= 10f64.powi(exponent);
        if crate::numfmt::rounded(value, decimals)
            .parse::<f64>()
            .is_ok_and(|v| v >= 10f64.powi(group))
        {
            value /= 10.0;
            exponent += 1;
        }
    }
    let text = rounded(value, decimals);
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let whole = if whole == "0" { "" } else { whole };
    let negative = n < 0.0 && text.bytes().any(|b| matches!(b, b'1'..=b'9'));

    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if s.parts.contains(&Part::General) {
        for part in &s.parts {
            match part {
                Part::General => out.push_str(&general(scaled)),
                Part::Literal(l) => out.push_str(l),
                Part::Percent => out.push('%'),
                _ => {}
            }
        }
        return out;
    }
    let whole_digits: Vec<char> = whole.chars().collect();
    let mut places_left = whole_places;
    let mut fraction_digits = fraction.chars();
    // Trailing zeros of the fraction are only shown for `0` places.
    let significant = fraction.trim_end_matches('0').len();
    let mut fraction_index = 0;
    let put_whole = |out: &mut String, place: usize, symbol: char| {
        // `place` counts from the right, starting at one.
        let shown = if place <= whole_digits.len() {
            Some(whole_digits[whole_digits.len() - place])
        } else {
            match symbol {
                '0' => Some('0'),
                '?' => Some(' '),
                _ => None,
            }
        };
        if let Some(c) = shown {
            out.push(c);
            if s.grouping && place > 1 && place % 3 == 1 && c != ' ' {
                out.push(',');
            }
        }
    };
    let mut in_fraction = false;
    let mut index = 0;
    while index < s.parts.len() {
        match &s.parts[index] {
            Part::Literal(l) => out.push_str(l),
            Part::Percent => out.push('%'),
            Part::Point => {
                in_fraction = true;
                out.push('.');
            }
            Part::Digit(symbol) if !in_fraction => {
                if places_left == whole_places {
                    // Digits beyond the places in the code all come first.
                    for place in (whole_places + 1..=whole_digits.len()).rev() {
                        put_whole(&mut out, place, '0');
                    }
                }
                put_whole(&mut out, places_left, *symbol);
                places_left -= 1;
            }
            Part::Digit(symbol) => {
                let digit = fraction_digits.next().unwrap_or('0');
                if fraction_index < significant || *symbol == '0' {
                    out.push(digit);
                } else if *symbol == '?' {
                    out.push(' ');
                }
                fraction_index += 1;
            }
            Part::Exponent(sign) => {
                out.push('E');
                if exponent < 0 {
                    out.push('-');
                } else if *sign == '+' {
                    out.push('+');
                }
                let width = digits(&s.parts[index..]);
                out.push_str(&format!("{:0width$}", exponent.abs()));
                // The exponent's own digit places are done.
                index += 1;
                while matches!(s.parts.get(index), Some(Part::Digit(_))) {
                    index += 1;
                }
                continue;
            }
            _ => {}
        }
        index += 1;
    }
    out
}

/// Rounds half away from zero on the decimal digits people see.
fn rounded(n: f64, decimals: usize) -> String {
    let decimals = decimals.min(30);
    let n = if n < 1e15 {
        crate::formula::eval_round(n, decimals as f64)
    } else {
        n
    };
    format!("{n:.decimals$}")
}

fn show_fraction(s: &Section, n: f64, scaled: f64) -> String {
    let slash = s.parts.iter().position(|p| *p == Part::Slash).unwrap_or(0);
    let run = |from: &mut dyn Iterator<Item = &Part>| {
        from.skip_while(|p| !matches!(p, Part::Digit(_)))
            .take_while(|p| matches!(p, Part::Digit(_)))
            .count()
    };
    let numerator_places = run(&mut s.parts[..slash].iter().rev());
    let all_before = s.parts[..slash]
        .iter()
        .filter(|p| matches!(p, Part::Digit(_)))
        .count();
    let mixed = all_before > numerator_places;
    let fixed: Option<u32> = s.parts.get(slash + 1).and_then(|p| match p {
        Part::Literal(l) => l.trim().parse().ok(),
        _ => None,
    });
    let places = run(&mut s.parts[slash + 1..].iter()).clamp(1, 4);
    let whole = if mixed { scaled.trunc() } else { 0.0 };
    let part = scaled - whole;
    let (mut top, mut bottom) = (0.0, 1.0);
    match fixed {
        Some(d) if d > 0 => (top, bottom) = ((part * f64::from(d)).round(), f64::from(d)),
        _ => {
            let mut best = f64::MAX;
            for d in 1..10u32.pow(places as u32) {
                let d = f64::from(d);
                let t = (part * d).round();
                let error = (part - t / d).abs();
                if error < best - 1e-12 {
                    best = error;
                    (top, bottom) = (t, d);
                }
            }
        }
    }
    let whole = if mixed && top == bottom {
        whole + 1.0
    } else {
        whole
    };
    let top = if mixed && top == bottom { 0.0 } else { top };
    let sign = if n < 0.0 { "-" } else { "" };
    match (mixed, top == 0.0) {
        (true, true) => format!("{sign}{whole}"),
        (true, false) if whole == 0.0 => format!("{sign}{top}/{bottom}"),
        (true, false) => format!("{sign}{whole} {top}/{bottom}"),
        (false, _) => format!("{sign}{top}/{bottom}"),
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

fn show_date(s: &Section, serial: f64) -> String {
    let precision = s.parts.iter().find_map(|p| match p {
        Part::Fraction(n) => Some(*n),
        _ => None,
    });
    let unit = 10f64.powi(precision.unwrap_or(0).min(3) as i32);
    // Work in the smallest unit shown, so that 23:59:59.9 does not become 23:59:60.
    let ticks = (serial * 86_400.0 * unit).round();
    let seconds = (ticks / unit).floor();
    let day = (seconds / 86_400.0).floor();
    let clock = (seconds - day * 86_400.0) as u32;
    let (year, month, date) = date::civil(day);
    let half = s.parts.iter().any(|p| matches!(p, Part::HalfDay(_)));
    let hour = clock / 3600;
    let mut out = String::new();
    for part in &s.parts {
        match part {
            Part::Literal(l) => out.push_str(l),
            Part::Date('y', n) if *n <= 2 => out.push_str(&format!("{:02}", year % 100)),
            Part::Date('y', _) => out.push_str(&format!("{year:04}")),
            Part::Date('m', n) => {
                let name = MONTHS[(month as usize).clamp(1, 12) - 1];
                match n {
                    1 => out.push_str(&month.to_string()),
                    2 => out.push_str(&format!("{month:02}")),
                    3 => out.push_str(&name[..3]),
                    5 => out.push_str(&name[..1]),
                    _ => out.push_str(name),
                }
            }
            Part::Date('d', n) => {
                let name = DAYS[date::weekday(day) as usize];
                match n {
                    1 => out.push_str(&date.to_string()),
                    2 => out.push_str(&format!("{date:02}")),
                    3 => out.push_str(&name[..3]),
                    _ => out.push_str(name),
                }
            }
            Part::Date(unit, n) => {
                let value = match unit {
                    'h' if half => (hour + 11) % 12 + 1,
                    'h' => hour,
                    'n' => clock / 60 % 60,
                    _ => clock % 60,
                };
                out.push_str(&if *n > 1 {
                    format!("{value:02}")
                } else {
                    value.to_string()
                });
            }
            Part::Elapsed(unit, n) => {
                let value = (seconds
                    / match unit {
                        'h' => 3600.0,
                        'm' => 60.0,
                        _ => 1.0,
                    })
                .floor();
                out.push_str(&format!("{value:0width$}", width = *n));
            }
            Part::HalfDay(long) => {
                let mark = if hour < 12 { "AM" } else { "PM" };
                out.push_str(if *long { mark } else { &mark[..1] });
            }
            Part::Fraction(n) => {
                let part = ticks - (ticks / unit).floor() * unit;
                let width = (*n).min(3);
                out.push_str(&format!(".{part:0width$}"));
            }
            _ => {}
        }
    }
    out
}

/// The format codes that files refer to by number only.
pub fn builtin(id: u32) -> Option<&'static str> {
    Some(match id {
        0 => "General",
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        5 => "$#,##0;-$#,##0",
        6 => "$#,##0;[Red]-$#,##0",
        7 => "$#,##0.00;-$#,##0.00",
        8 => "$#,##0.00;[Red]-$#,##0.00",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 => "# ?/?",
        13 => "# ??/??",
        14 => "dd/mm/yyyy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "dd/mm/yyyy h:mm",
        37 => "#,##0;-#,##0",
        38 => "#,##0;[Red]-#,##0",
        39 => "#,##0.00;-#,##0.00",
        40 => "#,##0.00;[Red]-#,##0.00",
        41 => "_-* #,##0_-;-* #,##0_-;_-* \"-\"_-;_-@_-",
        42 => "_-$* #,##0_-;-$* #,##0_-;_-$* \"-\"_-;_-@_-",
        43 => "_-* #,##0.00_-;-* #,##0.00_-;_-* \"-\"??_-;_-@_-",
        44 => "_-$* #,##0.00_-;-$* #,##0.00_-;_-$* \"-\"??_-;_-@_-",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mm:ss.0",
        48 => "##0.0E+0",
        49 => "@",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(n: f64, code: &str) -> String {
        format(&Value::Number(n), code, false).text
    }

    #[test]
    fn numbers() {
        for (n, code, text) in [
            (1234.5, "#,##0.00", "1,234.50"),
            (1234567.0, "#,##0", "1,234,567"),
            (0.0, "#,##0", "0"),
            (0.5, "#.##", ".5"),
            (-5.0, "0.0", "-5.0"),
            (-0.001, "0.00", "0.00"),
            (0.075, "0.0%", "7.5%"),
            (0.07, "0%", "7%"),
            (2.675, "0.00", "2.68"),
            (1234.5, "$#,##0;-$#,##0", "$1,235"),
            (-1234.5, "$#,##0;-$#,##0", "-$1,235"),
            (-3.0, "0;(0)", "(3)"),
            (0.0, "0;-0;\"none\"", "none"),
            (12345.0, "0.00E+00", "1.23E+04"),
            (0.00012, "0.0E+0", "1.2E-4"),
            (99999.0, "0.0E+0", "1.0E+5"),
            (1500000.0, "0.0,,\"M\"", "1.5M"),
            (5.0, "000", "005"),
            (1234.0, "0 \"pcs\"", "1234 pcs"),
            (1.5, "# ?/?", "1 1/2"),
            (0.333, "# ??/??", "1/3"),
            (5.0, "General", "5"),
            (5.0, "General\" kg\"", "5 kg"),
            (5551234.0, "000-0000", "555-1234"),
            (12.0, "[$€-407]#,##0.00", "€12.00"),
            (7.0, "[>5]\"high\";\"low\"", "high"),
            (1.0, "[>5]\"high\";\"low\"", "low"),
        ] {
            assert_eq!(show(n, code), text, "{n} {code}");
        }
        assert_eq!(
            format(&Value::Number(-1.0), "0;[Red]-0", false).color,
            Some("#ff0000")
        );
    }

    #[test]
    fn dates_and_times() {
        let n = 46382.75 + 5.0 / 86400.0;
        for (code, text) in [
            ("yyyy-mm-dd", "2026-12-26"),
            ("d mmm yy", "26 Dec 26"),
            ("dddd, mmmm d", "Saturday, December 26"),
            ("dd/mm/yyyy h:mm", "26/12/2026 18:00"),
            ("h:mm:ss AM/PM", "6:00:05 PM"),
            ("mm:ss", "00:05"),
            ("m/d", "12/26"),
        ] {
            assert_eq!(show(n, code), text, "{code}");
        }
        assert_eq!(show(1.5, "[h]:mm"), "36:00");
        assert_eq!(show(0.999999999, "h:mm:ss"), "0:00:00");
        assert_eq!(show(-1.0, "yyyy"), "########");
        assert!(
            is_date("dd/mm/yyyy")
                && is_date("[h]:mm")
                && !is_date("#,##0.00")
                && !is_date("0 \"days\"")
        );
    }

    #[test]
    fn text_uses_its_section() {
        assert_eq!(
            format(&Value::text("a"), "0;-0;0;\"<\"@\">\"", false).text,
            "<a>"
        );
        assert_eq!(format(&Value::text("a"), "0.00", false).text, "a");
    }

    #[test]
    fn odd_codes_do_not_panic() {
        for code in [
            "[", "\"", "\\", "_", "*", ";;;;;", "[$", "E+", "0E+", "/", "0/", "?/0", "[h", "s.000",
            ".", ",", "%%%", "#,",
        ] {
            for n in [0.0, 1.5, -1e300, 1e-300, 46382.5] {
                let _ = show(n, code);
            }
            let _ = format(&Value::text("x"), code, true);
        }
    }
}
