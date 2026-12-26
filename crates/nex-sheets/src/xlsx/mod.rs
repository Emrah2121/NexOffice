//! XLSX files.

mod drawing;
mod read;
mod styles;
mod write;

pub use read::read;
pub use write::write;

/// Functions added after Excel 2007. Files store them with a prefix.
const PREFIXED: &[&str] = &[
    "ACOT",
    "ACOTH",
    "AGGREGATE",
    "ARABIC",
    "ARRAYTOTEXT",
    "BASE",
    "BETA.DIST",
    "BETA.INV",
    "BINOM.DIST",
    "BINOM.INV",
    "BITAND",
    "BITLSHIFT",
    "BITOR",
    "BITRSHIFT",
    "BITXOR",
    "BYCOL",
    "BYROW",
    "CEILING.MATH",
    "CEILING.PRECISE",
    "CHISQ.DIST",
    "CHISQ.DIST.RT",
    "CHISQ.INV",
    "CHISQ.INV.RT",
    "CHISQ.TEST",
    "CHOOSECOLS",
    "CHOOSEROWS",
    "COMBINA",
    "CONCAT",
    "CONFIDENCE.NORM",
    "CONFIDENCE.T",
    "COT",
    "COTH",
    "COVARIANCE.P",
    "COVARIANCE.S",
    "CSC",
    "CSCH",
    "DAYS",
    "DECIMAL",
    "DROP",
    "ENCODEURL",
    "EXPAND",
    "EXPON.DIST",
    "F.DIST",
    "F.INV",
    "F.TEST",
    "FILTERXML",
    "FLOOR.MATH",
    "FORECAST.ETS",
    "FORECAST.LINEAR",
    "FORMULATEXT",
    "GAMMA",
    "GAMMA.DIST",
    "GAMMA.INV",
    "GAUSS",
    "HSTACK",
    "HYPGEOM.DIST",
    "IFNA",
    "IFS",
    "IMAGE",
    "ISFORMULA",
    "ISOWEEKNUM",
    "LAMBDA",
    "LET",
    "LOGNORM.DIST",
    "LOGNORM.INV",
    "MAKEARRAY",
    "MAP",
    "MAXIFS",
    "MINIFS",
    "MODE.MULT",
    "MODE.SNGL",
    "MUNIT",
    "NEGBINOM.DIST",
    "NORM.DIST",
    "NORM.INV",
    "NORM.S.DIST",
    "NORM.S.INV",
    "NUMBERVALUE",
    "PDURATION",
    "PERCENTILE.EXC",
    "PERCENTILE.INC",
    "PERCENTRANK.EXC",
    "PERCENTRANK.INC",
    "PERMUTATIONA",
    "PHI",
    "POISSON.DIST",
    "QUARTILE.EXC",
    "QUARTILE.INC",
    "RANDARRAY",
    "RANK.AVG",
    "RANK.EQ",
    "REDUCE",
    "RRI",
    "SCAN",
    "SEC",
    "SECH",
    "SEQUENCE",
    "SHEET",
    "SHEETS",
    "SKEW.P",
    "SORTBY",
    "STDEV.P",
    "STDEV.S",
    "SWITCH",
    "T.DIST",
    "T.DIST.2T",
    "T.DIST.RT",
    "T.INV",
    "T.INV.2T",
    "T.TEST",
    "TAKE",
    "TEXTAFTER",
    "TEXTBEFORE",
    "TEXTJOIN",
    "TEXTSPLIT",
    "TOCOL",
    "TOROW",
    "UNICHAR",
    "UNICODE",
    "UNIQUE",
    "VALUETOTEXT",
    "VAR.P",
    "VAR.S",
    "VSTACK",
    "WEBSERVICE",
    "WEIBULL.DIST",
    "WRAPCOLS",
    "WRAPROWS",
    "XLOOKUP",
    "XMATCH",
    "XOR",
    "Z.TEST",
];

/// Removes the storage prefixes, outside of quoted text.
pub(crate) fn strip_prefixes(formula: &str) -> String {
    if !formula.contains("_xl") {
        return formula.to_owned();
    }
    outside_quotes(formula, |part| {
        part.replace("_xlfn.", "")
            .replace("_xlws.", "")
            .replace("_xlpm.", "")
    })
}

/// Adds the prefixes that other programs expect in files.
pub(crate) fn add_prefixes(formula: &str) -> String {
    outside_quotes(formula, |part| {
        let mut out = String::with_capacity(part.len());
        let mut word = 0;
        let is_word = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '!');
        for (i, c) in part.char_indices() {
            if is_word(c) {
                continue;
            }
            let name = &part[word..i];
            if c == '(' {
                let upper = name.to_ascii_uppercase();
                if PREFIXED.binary_search(&upper.as_str()).is_ok() {
                    out.push_str("_xlfn.");
                } else if matches!(upper.as_str(), "FILTER" | "SORT") {
                    out.push_str("_xlfn._xlws.");
                }
            }
            out.push_str(name);
            out.push(c);
            word = i + c.len_utf8();
        }
        out.push_str(&part[word..]);
        out
    })
}

fn outside_quotes(text: &str, change: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut start, mut quote) = (0, None);
    for (i, c) in text.char_indices() {
        match quote {
            Some(q) if c == q => {
                out.push_str(&text[start..=i]);
                (start, quote) = (i + 1, None);
            }
            None if matches!(c, '"' | '\'') => {
                out.push_str(&change(&text[start..i]));
                (start, quote) = (i, Some(c));
            }
            _ => {}
        }
    }
    if quote.is_some() {
        out.push_str(&text[start..]);
    } else {
        out.push_str(&change(&text[start..]));
    }
    out
}

/// Files write control characters as `_x000D_`.
pub(crate) fn decode_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("_x") {
        out.push_str(&rest[..at]);
        match escape_at(&rest[at..]) {
            Some(c) => {
                out.push(c);
                rest = &rest[at + 7..];
            }
            None => {
                out.push_str("_x");
                rest = &rest[at + 2..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn escape_at(text: &str) -> Option<char> {
    let hex = text.get(2..6)?;
    (text.as_bytes().get(6) == Some(&b'_') && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(hex, 16).ok().and_then(char::from_u32))
        .flatten()
}

pub(crate) fn encode_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        if c == '_' && text[i..].starts_with("_x") && escape_at(&text[i..]).is_some() {
            out.push_str("_x005F_");
        } else if c < ' ' && !matches!(c, '\n' | '\t') {
            out.push_str(&format!("_x{:04X}_", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_come_and_go() {
        assert!(PREFIXED.is_sorted());
        let shown = "IFS(A1>1,\"IFS(\",TRUE,XLOOKUP(1,'XOR(1)'!A:A,B:B))+SUM(1)";
        let stored = "_xlfn.IFS(A1>1,\"IFS(\",TRUE,_xlfn.XLOOKUP(1,'XOR(1)'!A:A,B:B))+SUM(1)";
        assert_eq!(add_prefixes(shown), stored);
        assert_eq!(strip_prefixes(stored), shown);
        assert_eq!(strip_prefixes("_xlfn._xlws.SORT(A1:A3)"), "SORT(A1:A3)");
        assert_eq!(add_prefixes("SORT(A1:A3)"), "_xlfn._xlws.SORT(A1:A3)");
    }

    #[test]
    fn control_characters_survive() {
        for text in ["a\rb", "_x000D_", "_x", "plain_x12", "é_x0041_", "\u{1}"] {
            assert_eq!(decode_text(&encode_text(text)), text);
        }
        assert_eq!(decode_text("a_x000D_b"), "a\rb");
    }
}
