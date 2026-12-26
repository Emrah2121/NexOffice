//! The worksheet functions.

use std::sync::Arc;

use super::eval::{Context, Grid, Operand};
use super::parser::Expr;
use crate::address::Area;
use crate::date;
use crate::value::{ErrorKind, Value, fold};

const MANY: usize = 255;

/// Name, fewest and most arguments. Sorted, for binary search.
const TABLE: &[(&str, usize, usize)] = &[
    ("ABS", 1, 1),
    ("ACOS", 1, 1),
    ("AND", 1, MANY),
    ("ASIN", 1, 1),
    ("ATAN", 1, 1),
    ("ATAN2", 2, 2),
    ("AVERAGE", 1, MANY),
    ("AVERAGEIF", 2, 3),
    ("AVERAGEIFS", 3, MANY),
    ("CEILING", 2, 2),
    ("CEILING.MATH", 1, 3),
    ("CHAR", 1, 1),
    ("CHOOSE", 2, MANY),
    ("CLEAN", 1, 1),
    ("CODE", 1, 1),
    ("COLUMN", 0, 1),
    ("COLUMNS", 1, 1),
    ("COMBIN", 2, 2),
    ("CONCAT", 1, MANY),
    ("CONCATENATE", 1, MANY),
    ("COS", 1, 1),
    ("COSH", 1, 1),
    ("COUNT", 1, MANY),
    ("COUNTA", 1, MANY),
    ("COUNTBLANK", 1, 1),
    ("COUNTIF", 2, 2),
    ("COUNTIFS", 2, MANY),
    ("DATE", 3, 3),
    ("DATEDIF", 3, 3),
    ("DATEVALUE", 1, 1),
    ("DAY", 1, 1),
    ("DAYS", 2, 2),
    ("DEGREES", 1, 1),
    ("EDATE", 2, 2),
    ("EOMONTH", 2, 2),
    ("EVEN", 1, 1),
    ("EXACT", 2, 2),
    ("EXP", 1, 1),
    ("FACT", 1, 1),
    ("FALSE", 0, 0),
    ("FIND", 2, 3),
    ("FLOOR", 2, 2),
    ("FLOOR.MATH", 1, 3),
    ("FV", 3, 5),
    ("GCD", 1, MANY),
    ("HLOOKUP", 3, 4),
    ("HOUR", 1, 1),
    ("IF", 2, 3),
    ("IFERROR", 2, 2),
    ("IFNA", 2, 2),
    ("IFS", 2, MANY),
    ("INDEX", 2, 3),
    ("INT", 1, 1),
    ("IRR", 1, 2),
    ("ISBLANK", 1, 1),
    ("ISERR", 1, 1),
    ("ISERROR", 1, 1),
    ("ISEVEN", 1, 1),
    ("ISLOGICAL", 1, 1),
    ("ISNA", 1, 1),
    ("ISNONTEXT", 1, 1),
    ("ISNUMBER", 1, 1),
    ("ISODD", 1, 1),
    ("ISTEXT", 1, 1),
    ("LARGE", 2, 2),
    ("LCM", 1, MANY),
    ("LEFT", 1, 2),
    ("LEN", 1, 1),
    ("LN", 1, 1),
    ("LOG", 1, 2),
    ("LOG10", 1, 1),
    ("LOWER", 1, 1),
    ("MATCH", 2, 3),
    ("MAX", 1, MANY),
    ("MAXIFS", 3, MANY),
    ("MEDIAN", 1, MANY),
    ("MID", 3, 3),
    ("MIN", 1, MANY),
    ("MINIFS", 3, MANY),
    ("MINUTE", 1, 1),
    ("MOD", 2, 2),
    ("MODE", 1, MANY),
    ("MODE.SNGL", 1, MANY),
    ("MONTH", 1, 1),
    ("MROUND", 2, 2),
    ("N", 1, 1),
    ("NA", 0, 0),
    ("NETWORKDAYS", 2, 3),
    ("NOT", 1, 1),
    ("NOW", 0, 0),
    ("NPER", 3, 5),
    ("NPV", 2, MANY),
    ("ODD", 1, 1),
    ("OR", 1, MANY),
    ("PERCENTILE", 2, 2),
    ("PERCENTILE.INC", 2, 2),
    ("PI", 0, 0),
    ("PMT", 3, 5),
    ("POWER", 2, 2),
    ("PRODUCT", 1, MANY),
    ("PROPER", 1, 1),
    ("PV", 3, 5),
    ("QUARTILE", 2, 2),
    ("QUARTILE.INC", 2, 2),
    ("QUOTIENT", 2, 2),
    ("RADIANS", 1, 1),
    ("RAND", 0, 0),
    ("RANDBETWEEN", 2, 2),
    ("RANK", 2, 3),
    ("RANK.EQ", 2, 3),
    ("REPLACE", 4, 4),
    ("REPT", 2, 2),
    ("RIGHT", 1, 2),
    ("ROUND", 2, 2),
    ("ROUNDDOWN", 2, 2),
    ("ROUNDUP", 2, 2),
    ("ROW", 0, 1),
    ("ROWS", 1, 1),
    ("SEARCH", 2, 3),
    ("SECOND", 1, 1),
    ("SIGN", 1, 1),
    ("SIN", 1, 1),
    ("SINH", 1, 1),
    ("SMALL", 2, 2),
    ("SQRT", 1, 1),
    ("STDEV", 1, MANY),
    ("STDEV.P", 1, MANY),
    ("STDEV.S", 1, MANY),
    ("STDEVP", 1, MANY),
    ("SUBSTITUTE", 3, 4),
    ("SUBTOTAL", 2, MANY),
    ("SUM", 1, MANY),
    ("SUMIF", 2, 3),
    ("SUMIFS", 3, MANY),
    ("SUMPRODUCT", 1, MANY),
    ("SUMSQ", 1, MANY),
    ("SWITCH", 3, MANY),
    ("T", 1, 1),
    ("TAN", 1, 1),
    ("TANH", 1, 1),
    ("TEXT", 2, 2),
    ("TEXTJOIN", 3, MANY),
    ("TIME", 3, 3),
    ("TODAY", 0, 0),
    ("TRIM", 1, 1),
    ("TRUE", 0, 0),
    ("TRUNC", 1, 2),
    ("UNICHAR", 1, 1),
    ("UNICODE", 1, 1),
    ("UPPER", 1, 1),
    ("VALUE", 1, 1),
    ("VAR", 1, MANY),
    ("VAR.P", 1, MANY),
    ("VAR.S", 1, MANY),
    ("VARP", 1, MANY),
    ("VLOOKUP", 3, 4),
    ("WEEKDAY", 1, 2),
    ("WEEKNUM", 1, 2),
    ("WORKDAY", 2, 3),
    ("XLOOKUP", 3, 6),
    ("XOR", 1, MANY),
    ("YEAR", 1, 1),
];

pub const NAMES: [&str; TABLE.len()] = {
    let mut names = [""; TABLE.len()];
    let mut i = 0;
    while i < TABLE.len() {
        names[i] = TABLE[i].0;
        i += 1;
    }
    names
};

/// Excel functions that files may contain but NexOffice does not calculate.
const ELSEWHERE: &[&str] = &[
    "ACCRINT",
    "ACCRINTM",
    "ACOSH",
    "ACOT",
    "ACOTH",
    "ADDRESS",
    "AGGREGATE",
    "AMORDEGRC",
    "AMORLINC",
    "ARABIC",
    "AREAS",
    "ASC",
    "ASINH",
    "ATANH",
    "AVEDEV",
    "AVERAGEA",
    "BAHTTEXT",
    "BASE",
    "BESSELI",
    "BESSELJ",
    "BESSELK",
    "BESSELY",
    "BETA.DIST",
    "BETA.INV",
    "BETADIST",
    "BETAINV",
    "BIN2DEC",
    "BIN2HEX",
    "BIN2OCT",
    "BINOM.DIST",
    "BINOM.INV",
    "BINOMDIST",
    "BITAND",
    "BITLSHIFT",
    "BITOR",
    "BITRSHIFT",
    "BITXOR",
    "BYCOL",
    "BYROW",
    "CEILING.PRECISE",
    "CELL",
    "CHIDIST",
    "CHIINV",
    "CHISQ.DIST",
    "CHISQ.DIST.RT",
    "CHISQ.INV",
    "CHISQ.INV.RT",
    "CHISQ.TEST",
    "CHITEST",
    "CHOOSECOLS",
    "CHOOSEROWS",
    "COMBINA",
    "COMPLEX",
    "CONFIDENCE",
    "CONFIDENCE.NORM",
    "CONFIDENCE.T",
    "CONVERT",
    "CORREL",
    "COT",
    "COTH",
    "COUPDAYBS",
    "COUPDAYS",
    "COUPDAYSNC",
    "COUPNCD",
    "COUPNUM",
    "COUPPCD",
    "COVAR",
    "COVARIANCE.P",
    "COVARIANCE.S",
    "CRITBINOM",
    "CSC",
    "CSCH",
    "CUBEMEMBER",
    "CUBEVALUE",
    "CUMIPMT",
    "CUMPRINC",
    "DAVERAGE",
    "DAYS360",
    "DB",
    "DBCS",
    "DCOUNT",
    "DCOUNTA",
    "DDB",
    "DEC2BIN",
    "DEC2HEX",
    "DEC2OCT",
    "DECIMAL",
    "DELTA",
    "DEVSQ",
    "DGET",
    "DISC",
    "DMAX",
    "DMIN",
    "DOLLAR",
    "DOLLARDE",
    "DOLLARFR",
    "DPRODUCT",
    "DROP",
    "DSTDEV",
    "DSTDEVP",
    "DSUM",
    "DURATION",
    "DVAR",
    "DVARP",
    "EFFECT",
    "ENCODEURL",
    "ERF",
    "ERFC",
    "ERROR.TYPE",
    "EXPAND",
    "EXPON.DIST",
    "EXPONDIST",
    "F.DIST",
    "F.INV",
    "F.TEST",
    "FACTDOUBLE",
    "FDIST",
    "FILTER",
    "FILTERXML",
    "FINDB",
    "FINV",
    "FISHER",
    "FISHERINV",
    "FIXED",
    "FORECAST",
    "FORECAST.ETS",
    "FORECAST.LINEAR",
    "FORMULATEXT",
    "FREQUENCY",
    "FTEST",
    "FVSCHEDULE",
    "GAMMA",
    "GAMMA.DIST",
    "GAMMA.INV",
    "GAMMADIST",
    "GAMMAINV",
    "GAMMALN",
    "GAUSS",
    "GEOMEAN",
    "GESTEP",
    "GETPIVOTDATA",
    "GROWTH",
    "HARMEAN",
    "HEX2BIN",
    "HEX2DEC",
    "HEX2OCT",
    "HSTACK",
    "HYPERLINK",
    "HYPGEOM.DIST",
    "HYPGEOMDIST",
    "IMABS",
    "IMAGE",
    "IMAGINARY",
    "IMREAL",
    "IMSUM",
    "INDIRECT",
    "INFO",
    "INTERCEPT",
    "INTRATE",
    "IPMT",
    "ISFORMULA",
    "ISO.CEILING",
    "ISOWEEKNUM",
    "ISPMT",
    "ISREF",
    "KURT",
    "LAMBDA",
    "LEFTB",
    "LENB",
    "LET",
    "LINEST",
    "LOGEST",
    "LOGINV",
    "LOGNORM.DIST",
    "LOGNORM.INV",
    "LOGNORMDIST",
    "LOOKUP",
    "MAKEARRAY",
    "MAP",
    "MAXA",
    "MDETERM",
    "MDURATION",
    "MIDB",
    "MINA",
    "MINVERSE",
    "MIRR",
    "MMULT",
    "MODE.MULT",
    "MULTINOMIAL",
    "MUNIT",
    "NEGBINOM.DIST",
    "NEGBINOMDIST",
    "NETWORKDAYS.INTL",
    "NOMINAL",
    "NORM.DIST",
    "NORM.INV",
    "NORM.S.DIST",
    "NORM.S.INV",
    "NORMDIST",
    "NORMINV",
    "NORMSDIST",
    "NORMSINV",
    "NUMBERVALUE",
    "OCT2BIN",
    "OCT2DEC",
    "OCT2HEX",
    "ODDFPRICE",
    "ODDFYIELD",
    "OFFSET",
    "PDURATION",
    "PEARSON",
    "PERCENTILE.EXC",
    "PERCENTRANK",
    "PERCENTRANK.EXC",
    "PERCENTRANK.INC",
    "PERMUT",
    "PERMUTATIONA",
    "PHI",
    "PHONETIC",
    "POISSON",
    "POISSON.DIST",
    "PPMT",
    "PRICE",
    "PRICEDISC",
    "PRICEMAT",
    "PROB",
    "QUARTILE.EXC",
    "RANDARRAY",
    "RANK.AVG",
    "RATE",
    "RECEIVED",
    "REDUCE",
    "REPLACEB",
    "RIGHTB",
    "ROMAN",
    "RRI",
    "RSQ",
    "RTD",
    "SCAN",
    "SEARCHB",
    "SEC",
    "SECH",
    "SEQUENCE",
    "SERIESSUM",
    "SHEET",
    "SHEETS",
    "SKEW",
    "SKEW.P",
    "SLN",
    "SLOPE",
    "SORT",
    "SORTBY",
    "SQRTPI",
    "STANDARDIZE",
    "STDEVA",
    "STDEVPA",
    "STEYX",
    "SUMX2MY2",
    "SUMX2PY2",
    "SUMXMY2",
    "SYD",
    "T.DIST",
    "T.DIST.2T",
    "T.DIST.RT",
    "T.INV",
    "T.INV.2T",
    "T.TEST",
    "TAKE",
    "TBILLEQ",
    "TBILLPRICE",
    "TBILLYIELD",
    "TDIST",
    "TEXTAFTER",
    "TEXTBEFORE",
    "TEXTSPLIT",
    "TIMEVALUE",
    "TINV",
    "TOCOL",
    "TOROW",
    "TRANSPOSE",
    "TREND",
    "TRIMMEAN",
    "TTEST",
    "TYPE",
    "UNIQUE",
    "VALUETOTEXT",
    "VARA",
    "VARPA",
    "VDB",
    "VSTACK",
    "WEBSERVICE",
    "WEIBULL",
    "WEIBULL.DIST",
    "WORKDAY.INTL",
    "WRAPCOLS",
    "WRAPROWS",
    "XIRR",
    "XMATCH",
    "XNPV",
    "YEARFRAC",
    "YIELD",
    "YIELDDISC",
    "YIELDMAT",
    "Z.TEST",
    "ZTEST",
];

pub fn arity(name: &str) -> Option<(usize, usize)> {
    let at = TABLE.binary_search_by(|e| e.0.cmp(name)).ok()?;
    Some((TABLE[at].1, TABLE[at].2))
}

pub fn is_known_elsewhere(name: &str) -> bool {
    ELSEWHERE.binary_search(&name).is_ok()
}

/// SUBTOTAL depends on which rows a filter hides, so it is always recalculated.
pub fn is_volatile(name: &str) -> bool {
    matches!(name, "NOW" | "TODAY" | "RAND" | "RANDBETWEEN" | "SUBTOTAL")
}

type Outcome = Result<Value, ErrorKind>;

pub fn call(c: &Context, name: &str, args: &[Expr]) -> Operand {
    // Functions that choose which argument to calculate, or return a range.
    match name {
        "IF" => {
            let test = c.eval(&args[0]);
            if c.array && matches!(&test, Operand::Area(..) | Operand::Grid(_)) {
                let yes = c.eval(&args[1]);
                let no = args
                    .get(2)
                    .map_or(Operand::Value(Value::Bool(false)), |a| c.eval(a));
                return c.map(&[test, yes, no], &|v| match v[0].as_bool() {
                    Ok(true) => v[1].clone(),
                    Ok(false) => v[2].clone(),
                    Err(e) => Value::Error(e),
                });
            }
            return match c.scalar(test).as_bool() {
                Err(e) => Operand::Value(Value::Error(e)),
                Ok(true) => c.eval(&args[1]),
                Ok(false) => args
                    .get(2)
                    .map_or(Operand::Value(Value::Bool(false)), |a| c.eval(a)),
            };
        }
        "CHOOSE" => {
            return match c.value(&args[0]).as_number() {
                Ok(n) if n >= 1.0 && (n as usize) < args.len() => c.eval(&args[n as usize]),
                Ok(_) => Operand::Value(Value::Error(ErrorKind::Value)),
                Err(e) => Operand::Value(Value::Error(e)),
            };
        }
        "INDEX" => return index(c, args).unwrap_or_else(|e| Operand::Value(Value::Error(e))),
        _ => {}
    }
    if let Some(result) = lazy(c, name, args) {
        return Operand::Value(result.unwrap_or_else(Value::Error));
    }
    if let Some(result) = ranges(c, name, args) {
        return Operand::Value(result.unwrap_or_else(Value::Error));
    }
    let operands: Vec<Operand> = args.iter().map(|a| c.eval(a)).collect();
    let name: &str = name;
    c.map(&operands, &|values| {
        single(c, name, values).unwrap_or_else(Value::Error)
    })
}

fn lazy(c: &Context, name: &str, args: &[Expr]) -> Option<Outcome> {
    let is_error = |v: &Value, only_na: bool| match v {
        Value::Error(ErrorKind::Na) => true,
        Value::Error(_) => !only_na,
        _ => false,
    };
    Some(match name {
        "IFERROR" | "IFNA" => {
            let value = c.value(&args[0]);
            Ok(if is_error(&value, name == "IFNA") {
                c.value(&args[1])
            } else {
                value
            })
        }
        "IFS" => {
            for pair in args.chunks(2) {
                match c.value(&pair[0]).as_bool() {
                    Err(e) => return Some(Err(e)),
                    Ok(true) => return Some(pair.get(1).map(|e| c.value(e)).ok_or(ErrorKind::Na)),
                    Ok(false) => {}
                }
            }
            Err(ErrorKind::Na)
        }
        "SWITCH" => {
            let subject = c.value(&args[0]);
            if let Value::Error(e) = subject {
                return Some(Err(e));
            }
            for pair in args[1..].chunks(2) {
                if let [case, result] = pair {
                    if subject.equals(&c.value(case)) {
                        return Some(Ok(c.value(result)));
                    }
                } else {
                    return Some(Ok(c.value(&pair[0])));
                }
            }
            Err(ErrorKind::Na)
        }
        "ROW" | "COLUMN" => {
            let (mut row, mut col) = (c.row, c.col);
            if let Some(arg) = args.first() {
                match c.eval(arg) {
                    Operand::Area(_, a) => (row, col) = (a.r1, a.c1),
                    Operand::Value(Value::Error(e)) => return Some(Err(e)),
                    _ => return Some(Err(ErrorKind::Value)),
                }
            }
            Ok(Value::Number(
                f64::from(if name == "ROW" { row } else { col }) + 1.0,
            ))
        }
        "ROWS" | "COLUMNS" => match c.eval(&args[0]) {
            Operand::Area(_, a) => Ok(Value::Number(f64::from(if name == "ROWS" {
                a.rows()
            } else {
                a.cols()
            }))),
            Operand::Grid(g) => Ok(Value::Number(
                if name == "ROWS" { g.rows() } else { g.cols } as f64,
            )),
            Operand::Value(Value::Error(e)) => Err(e),
            Operand::Value(_) => Ok(Value::Number(1.0)),
        },
        _ => return None,
    })
}

/// Visits the values of an argument. The flag tells whether they come from cells, where
/// text and booleans are ignored by most functions instead of being converted.
fn each(c: &Context, arg: &Expr, visit: &mut dyn FnMut(&Value, bool)) {
    match c.eval(arg) {
        Operand::Value(v) => visit(&v, false),
        Operand::Grid(g) => g.cells.iter().for_each(|v| visit(v, true)),
        Operand::Area(sheet, area) => c.source.each(sheet, area, &mut |_, _, v| visit(v, true)),
    }
}

fn numbers(c: &Context, args: &[Expr]) -> Result<Vec<f64>, ErrorKind> {
    let mut out = Vec::new();
    fold_numbers(c, args, &mut |n| out.push(n))?;
    Ok(out)
}

fn fold_numbers(c: &Context, args: &[Expr], add: &mut dyn FnMut(f64)) -> Result<(), ErrorKind> {
    let mut error = None;
    for arg in args {
        let missing = matches!(arg, Expr::Missing);
        each(c, arg, &mut |v, from_cells| match v {
            Value::Number(n) => add(*n),
            Value::Error(e) => {
                error.get_or_insert(*e);
            }
            _ if from_cells => {}
            Value::Empty if !missing => {}
            v => match v.as_number() {
                Ok(n) => add(n),
                Err(e) => {
                    error.get_or_insert(e);
                }
            },
        });
        if let Some(e) = error {
            return Err(e);
        }
    }
    Ok(())
}

/// Neumaier summation: long columns of cents add up exactly as people expect.
#[derive(Default)]
struct Sum {
    total: f64,
    lost: f64,
    count: usize,
}

impl Sum {
    fn add(&mut self, n: f64) {
        let next = self.total + n;
        self.lost += if self.total.abs() >= n.abs() {
            (self.total - next) + n
        } else {
            (n - next) + self.total
        };
        self.total = next;
        self.count += 1;
    }

    fn value(&self) -> f64 {
        if self.total.is_finite() {
            self.total + self.lost
        } else {
            self.total
        }
    }
}

fn sum_of(values: &[f64]) -> f64 {
    let mut sum = Sum::default();
    values.iter().for_each(|n| sum.add(*n));
    sum.value()
}

fn statistic(name: &str, mut n: Vec<f64>) -> Outcome {
    let count = n.len() as f64;
    let variance = |sample: bool| {
        let divisor = if sample { count - 1.0 } else { count };
        if divisor <= 0.0 {
            return Err(ErrorKind::Div);
        }
        let mean = sum_of(&n) / count;
        Ok(sum_of(&n.iter().map(|v| (v - mean).powi(2)).collect::<Vec<_>>()) / divisor)
    };
    Ok(Value::number(match name {
        "SUM" => sum_of(&n),
        "AVERAGE" if n.is_empty() => return Err(ErrorKind::Div),
        "AVERAGE" => sum_of(&n) / count,
        "MIN" => n.iter().copied().reduce(f64::min).unwrap_or(0.0),
        "MAX" => n.iter().copied().reduce(f64::max).unwrap_or(0.0),
        "PRODUCT" if n.is_empty() => 0.0,
        "PRODUCT" => n.iter().product(),
        "SUMSQ" => n.iter().map(|v| v * v).sum(),
        "STDEV" | "STDEV.S" => variance(true)?.sqrt(),
        "STDEVP" | "STDEV.P" => variance(false)?.sqrt(),
        "VAR" | "VAR.S" => variance(true)?,
        "VARP" | "VAR.P" => variance(false)?,
        "MEDIAN" => return percentile(&mut n, 0.5),
        "MODE" | "MODE.SNGL" => {
            let mut best = (0.0, 1);
            for v in &n {
                let times = n.iter().filter(|o| *o == v).count();
                if times > best.1 {
                    best = (*v, times);
                }
            }
            if best.1 < 2 {
                return Err(ErrorKind::Na);
            }
            best.0
        }
        "GCD" | "LCM" => {
            if n.iter().any(|v| *v < 0.0 || *v > 9e15) {
                return Err(ErrorKind::Num);
            }
            let gcd = |mut a: f64, mut b: f64| {
                while b > 0.0 {
                    (a, b) = (b, a % b);
                }
                a
            };
            let mut whole = n.iter().map(|v| v.trunc());
            let first = whole.next().unwrap_or(0.0);
            if name == "GCD" {
                whole.fold(first, gcd)
            } else {
                whole.fold(first, |a, b| {
                    if a == 0.0 || b == 0.0 {
                        0.0
                    } else {
                        a / gcd(a, b) * b
                    }
                })
            }
        }
        _ => return Err(ErrorKind::Name),
    }))
}

fn percentile(n: &mut [f64], k: f64) -> Outcome {
    if n.is_empty() || !(0.0..=1.0).contains(&k) {
        return Err(ErrorKind::Num);
    }
    n.sort_by(f64::total_cmp);
    let position = k * (n.len() - 1) as f64;
    let (low, high) = (n[position.floor() as usize], n[position.ceil() as usize]);
    Ok(Value::number(low + (high - low) * position.fract()))
}

/// Functions that take whole ranges.
fn ranges(c: &Context, name: &str, args: &[Expr]) -> Option<Outcome> {
    let number = |i: usize| c.value(&args[i]).as_number();
    let result = || -> Outcome {
        match name {
            "SUM" => {
                let mut sum = Sum::default();
                fold_numbers(c, args, &mut |n| sum.add(n))?;
                Ok(Value::number(sum.value()))
            }
            "AVERAGE" | "MIN" | "MAX" | "PRODUCT" | "SUMSQ" | "STDEV" | "STDEV.S" | "STDEV.P"
            | "STDEVP" | "VAR" | "VAR.S" | "VAR.P" | "VARP" | "MEDIAN" | "MODE" | "MODE.SNGL"
            | "GCD" | "LCM" => statistic(name, numbers(c, args)?),
            "COUNT" => {
                let mut count = 0;
                for arg in args {
                    each(c, arg, &mut |v, from_cells| {
                        let counts = matches!(v, Value::Number(_))
                            || (!from_cells
                                && !matches!(v, Value::Error(_))
                                && v.as_number().is_ok());
                        count += usize::from(counts);
                    });
                }
                Ok(Value::Number(count as f64))
            }
            "COUNTA" => {
                let mut count = 0;
                for arg in args {
                    each(c, arg, &mut |v, from| {
                        count += usize::from(!(from && v.is_empty()))
                    });
                }
                Ok(Value::Number(count as f64))
            }
            "COUNTBLANK" => {
                let Operand::Area(sheet, area) = c.eval(&args[0]) else {
                    return Err(ErrorKind::Value);
                };
                let mut filled = 0u64;
                c.source.each(sheet, area, &mut |_, _, v| {
                    let blank = v.is_empty() || matches!(v, Value::Text(t) if t.is_empty());
                    filled += u64::from(!blank);
                });
                Ok(Value::Number((size(area) - filled) as f64))
            }
            "AND" | "OR" | "XOR" => {
                let (mut trues, mut seen, mut error) = (0, 0, None);
                for arg in args {
                    each(c, arg, &mut |v, from_cells| {
                        if from_cells && matches!(v, Value::Text(_) | Value::Empty) {
                            return;
                        }
                        match v.as_bool() {
                            Ok(b) => {
                                seen += 1;
                                trues += u32::from(b);
                            }
                            Err(e) => {
                                error.get_or_insert(e);
                            }
                        }
                    });
                }
                match error {
                    Some(e) => Err(e),
                    None if seen == 0 => Err(ErrorKind::Value),
                    None => Ok(Value::Bool(match name {
                        "AND" => trues == seen,
                        "OR" => trues > 0,
                        _ => trues % 2 == 1,
                    })),
                }
            }
            "LARGE" | "SMALL" => {
                let mut n = numbers(c, &args[..1])?;
                let k = number(1)?.ceil();
                if k < 1.0 || k as usize > n.len() {
                    return Err(ErrorKind::Num);
                }
                n.sort_by(f64::total_cmp);
                let k = k as usize;
                Ok(Value::Number(if name == "SMALL" {
                    n[k - 1]
                } else {
                    n[n.len() - k]
                }))
            }
            "RANK" | "RANK.EQ" => {
                let subject = number(0)?;
                let n = numbers(c, &args[1..2])?;
                let up = args.len() > 2 && number(2)? != 0.0;
                if !n.contains(&subject) {
                    return Err(ErrorKind::Na);
                }
                let better = n
                    .iter()
                    .filter(|v| if up { **v < subject } else { **v > subject });
                Ok(Value::Number(better.count() as f64 + 1.0))
            }
            "PERCENTILE" | "PERCENTILE.INC" => percentile(&mut numbers(c, &args[..1])?, number(1)?),
            "QUARTILE" | "QUARTILE.INC" => {
                percentile(&mut numbers(c, &args[..1])?, number(1)?.trunc() / 4.0)
            }
            "SUMPRODUCT" => sumproduct(c, args),
            "SUBTOTAL" => subtotal(c, args),
            "SUMIF" | "AVERAGEIF" => {
                let test = area_of(c, &args[0])?;
                let target = match args.get(2) {
                    Some(arg) => {
                        let (sheet, a) = area_of(c, arg)?;
                        // Only the first cell of the third argument counts.
                        let end = |start: u32, length: u32, max: u32| (start + length - 1).min(max);
                        (
                            sheet,
                            Area {
                                r2: end(a.r1, test.1.rows(), crate::address::MAX_ROWS - 1),
                                c2: end(a.c1, test.1.cols(), crate::address::MAX_COLS - 1),
                                ..a
                            },
                        )
                    }
                    None => test,
                };
                let pairs = [(test, Criterion::new(&c.value(&args[1])))];
                let n = conditional(c, target, &pairs)?;
                statistic(if name == "SUMIF" { "SUM" } else { "AVERAGE" }, n)
            }
            "SUMIFS" | "AVERAGEIFS" | "MINIFS" | "MAXIFS" => {
                let target = area_of(c, &args[0])?;
                let n = conditional(c, target, &criteria(c, &args[1..], Some(target.1))?)?;
                statistic(name.trim_end_matches("IFS"), n)
            }
            "COUNTIF" | "COUNTIFS" => count_if(c, &criteria(c, args, None)?),
            "MATCH" => {
                let subject = c.value(&args[0]);
                let mode = if args.len() > 2 { number(2)? } else { 1.0 };
                let list = line(c, &args[1])?;
                find(&subject, &list, mode).map(|i| Value::Number(i as f64 + 1.0))
            }
            "VLOOKUP" | "HLOOKUP" => {
                let subject = c.value(&args[0]);
                let vertical = name == "VLOOKUP";
                let offset = number(2)?.trunc();
                let near = args.len() < 4 || c.value(&args[3]).as_bool()?;
                if offset < 1.0 {
                    return Err(ErrorKind::Value);
                }
                let table = c.eval(&args[1]);
                let (rows, cols) = shape(c, &table)?;
                let width = if vertical { cols } else { rows };
                if offset > width as f64 {
                    return Err(ErrorKind::Ref);
                }
                let length = if vertical { rows } else { cols };
                let keys: Vec<Value> = match (&table, vertical) {
                    (Operand::Area(s, a), true) => column_values(c, *s, *a),
                    _ => (0..length)
                        .map(|i| {
                            if vertical {
                                pick(c, &table, i, 0)
                            } else {
                                pick(c, &table, 0, i)
                            }
                        })
                        .collect(),
                };
                let at = find(&subject, &keys, if near { 1.0 } else { 0.0 })?;
                let other = offset as usize - 1;
                Ok(if vertical {
                    pick(c, &table, at, other)
                } else {
                    pick(c, &table, other, at)
                })
            }
            "XLOOKUP" => {
                let subject = c.value(&args[0]);
                let keys = line(c, &args[1])?;
                let mode = if args.len() > 4 { number(4)? } else { 0.0 };
                let last_first = args.len() > 5 && number(5)? == -1.0;
                let found = x_find(&subject, &keys, mode, last_first);
                match found {
                    Some(at) => {
                        let result = c.eval(&args[2]);
                        let (rows, _) = shape(c, &result)?;
                        Ok(if rows == 1 {
                            pick(c, &result, 0, at)
                        } else {
                            pick(c, &result, at, 0)
                        })
                    }
                    None => match args.get(3) {
                        Some(e) if *e != Expr::Missing => Ok(c.value(e)),
                        _ => Err(ErrorKind::Na),
                    },
                }
            }
            "CONCAT" | "TEXTJOIN" => {
                let (separator, skip, rest) = if name == "CONCAT" {
                    ("".into(), true, args)
                } else {
                    (
                        c.value(&args[0]).as_text()?,
                        c.value(&args[1]).as_bool()?,
                        &args[2..],
                    )
                };
                let (mut parts, mut error) = (Vec::new(), None);
                for arg in rest {
                    each(c, arg, &mut |v, _| match v.as_text() {
                        Ok(t) if t.is_empty() && skip => {}
                        Ok(t) => parts.push(t),
                        Err(e) => {
                            error.get_or_insert(e);
                        }
                    });
                }
                error.map_or_else(|| text(parts.join(&*separator)), Err)
            }
            "NPV" => {
                let rate = number(0)?;
                let n = numbers(c, &args[1..])?;
                let total = n
                    .iter()
                    .enumerate()
                    .map(|(i, v)| v / (1.0 + rate).powi(i as i32 + 1));
                Ok(Value::number(total.sum()))
            }
            "IRR" => irr(
                &numbers(c, &args[..1])?,
                if args.len() > 1 { number(1)? } else { 0.1 },
            ),
            "NETWORKDAYS" | "WORKDAY" => {
                let start = number(0)?.floor();
                let amount = number(1)?.trunc();
                let free = if args.len() > 2 {
                    numbers(c, &args[2..])?
                } else {
                    Vec::new()
                };
                if amount.abs() > 1e6 && name == "WORKDAY" {
                    return Err(ErrorKind::Num);
                }
                let works = |d: f64| {
                    !matches!(date::weekday(d), 0 | 6) && !free.iter().any(|f| f.floor() == d)
                };
                if name == "NETWORKDAYS" {
                    let (a, b) = (start.min(amount), start.max(amount));
                    if b - a > 4e6 {
                        return Err(ErrorKind::Num);
                    }
                    let days = (a as i64..=b as i64).filter(|d| works(*d as f64)).count() as f64;
                    return Ok(Value::Number(if amount < start { -days } else { days }));
                }
                let (mut day, mut left) = (start, amount.abs());
                while left > 0.0 {
                    day += amount.signum();
                    left -= f64::from(u8::from(works(day)));
                }
                Ok(Value::Number(day))
            }
            _ => Err(ErrorKind::Name),
        }
    };
    let known = matches!(
        name,
        "SUM"
            | "AVERAGE"
            | "MIN"
            | "MAX"
            | "PRODUCT"
            | "SUMSQ"
            | "STDEV"
            | "STDEV.S"
            | "STDEV.P"
            | "STDEVP"
            | "VAR"
            | "VAR.S"
            | "VAR.P"
            | "VARP"
            | "MEDIAN"
            | "MODE"
            | "MODE.SNGL"
            | "GCD"
            | "LCM"
            | "COUNT"
            | "COUNTA"
            | "COUNTBLANK"
            | "AND"
            | "OR"
            | "XOR"
            | "LARGE"
            | "SMALL"
            | "RANK"
            | "RANK.EQ"
            | "PERCENTILE"
            | "PERCENTILE.INC"
            | "QUARTILE"
            | "QUARTILE.INC"
            | "SUMPRODUCT"
            | "SUBTOTAL"
            | "SUMIF"
            | "AVERAGEIF"
            | "SUMIFS"
            | "AVERAGEIFS"
            | "MINIFS"
            | "MAXIFS"
            | "COUNTIF"
            | "COUNTIFS"
            | "MATCH"
            | "VLOOKUP"
            | "HLOOKUP"
            | "XLOOKUP"
            | "CONCAT"
            | "TEXTJOIN"
            | "NPV"
            | "IRR"
            | "NETWORKDAYS"
            | "WORKDAY"
    );
    known.then(result)
}

fn size(a: Area) -> u64 {
    u64::from(a.rows()) * u64::from(a.cols())
}

fn area_of(c: &Context, arg: &Expr) -> Result<(usize, Area), ErrorKind> {
    match c.eval(arg) {
        Operand::Area(sheet, area) => Ok((sheet, area)),
        Operand::Value(Value::Error(e)) => Err(e),
        _ => Err(ErrorKind::Value),
    }
}

fn shape(c: &Context, operand: &Operand) -> Result<(usize, usize), ErrorKind> {
    Ok(match operand {
        Operand::Value(Value::Error(e)) => return Err(*e),
        Operand::Value(_) => (1, 1),
        Operand::Grid(g) => (g.rows(), g.cols),
        Operand::Area(sheet, area) => {
            let a = Area {
                c2: area.c2,
                ..c.clip(*sheet, *area)
            };
            (a.rows() as usize, a.cols() as usize)
        }
    })
}

fn pick(c: &Context, operand: &Operand, row: usize, col: usize) -> Value {
    match operand {
        Operand::Value(v) => v.clone(),
        Operand::Grid(g) => g
            .cells
            .get(row * g.cols + col)
            .cloned()
            .unwrap_or(Value::Error(ErrorKind::Ref)),
        Operand::Area(sheet, a) => c.source.value(*sheet, a.r1 + row as u32, a.c1 + col as u32),
    }
}

/// The first column of an area, down to the last row in use.
fn column_values(c: &Context, sheet: usize, area: Area) -> Vec<Value> {
    let a = Area {
        c2: area.c1,
        ..c.clip(sheet, area)
    };
    let mut out = vec![Value::Empty; a.rows() as usize];
    c.source.each(sheet, a, &mut |r, _, v| {
        out[(r - a.r1) as usize] = v.clone()
    });
    out
}

/// A one-dimensional range as a list.
fn line(c: &Context, arg: &Expr) -> Result<Vec<Value>, ErrorKind> {
    let operand = c.eval(arg);
    let (rows, cols) = shape(c, &operand)?;
    if rows > 1 && cols > 1 {
        return Err(ErrorKind::Na);
    }
    match &operand {
        Operand::Area(s, a) if cols == 1 => Ok(column_values(c, *s, *a)),
        _ => Ok(c.grid(&operand)?.cells),
    }
}

fn same_type(a: &Value, b: &Value) -> bool {
    matches!(
        (a, b),
        (Value::Number(_), Value::Number(_))
            | (Value::Text(_), Value::Text(_))
            | (Value::Bool(_), Value::Bool(_))
    )
}

fn find(subject: &Value, list: &[Value], mode: f64) -> Result<usize, ErrorKind> {
    if let Value::Error(e) = subject {
        return Err(*e);
    }
    let subject = if subject.is_empty() {
        &Value::Number(0.0)
    } else {
        subject
    };
    let found = if mode == 0.0 {
        let pattern = match subject {
            Value::Text(t) if t.contains(['*', '?', '~']) => Some(fold(t)),
            _ => None,
        };
        list.iter().position(|v| match (&pattern, v) {
            (Some(p), Value::Text(t)) => wildcard(p, &fold(t)),
            _ => same_type(subject, v) && subject.equals(v),
        })
    } else if mode > 0.0 {
        // Sorted ascending: the last value that is not larger.
        let mut best = None;
        for (i, v) in list
            .iter()
            .enumerate()
            .filter(|(_, v)| same_type(subject, v))
        {
            if v.compare(subject).is_gt() {
                break;
            }
            best = Some(i);
        }
        best
    } else {
        let mut best = None;
        for (i, v) in list
            .iter()
            .enumerate()
            .filter(|(_, v)| same_type(subject, v))
        {
            if v.compare(subject).is_lt() {
                break;
            }
            best = Some(i);
        }
        best
    };
    found.ok_or(ErrorKind::Na)
}

fn x_find(subject: &Value, list: &[Value], mode: f64, last_first: bool) -> Option<usize> {
    let exact = |v: &Value| match (mode == 2.0, subject, v) {
        (true, Value::Text(p), Value::Text(t)) => wildcard(&fold(p), &fold(t)),
        _ => (same_type(subject, v) && subject.equals(v)) || (subject.is_empty() && v.is_empty()),
    };
    let found = if last_first {
        list.iter().rposition(exact)
    } else {
        list.iter().position(exact)
    };
    if found.is_some() || !(mode == 1.0 || mode == -1.0) {
        return found;
    }
    let better = |a: &Value, b: &Value| {
        if mode < 0.0 {
            a.compare(b).is_gt()
        } else {
            a.compare(b).is_lt()
        }
    };
    let mut best: Option<usize> = None;
    for (i, v) in list
        .iter()
        .enumerate()
        .filter(|(_, v)| same_type(subject, v))
    {
        let side = v.compare(subject);
        let fits = if mode < 0.0 {
            side.is_lt()
        } else {
            side.is_gt()
        };
        if fits && best.is_none_or(|b| better(v, &list[b])) {
            best = Some(i);
        }
    }
    best
}

fn index(c: &Context, args: &[Expr]) -> Result<Operand, ErrorKind> {
    let table = c.eval(&args[0]);
    let number = |i: usize| match args.get(i) {
        Some(a) => c.value(a).as_number().map(f64::trunc),
        None => Ok(0.0),
    };
    let (rows, cols) = match &table {
        Operand::Area(_, a) => (a.rows() as usize, a.cols() as usize),
        other => shape(c, other)?,
    };
    let (mut row, mut col) = (number(1)?, number(2)?);
    if args.len() == 2 && rows == 1 && cols > 1 {
        (row, col) = (1.0, row);
    }
    if row < 0.0 || col < 0.0 {
        return Err(ErrorKind::Value);
    }
    if row > rows as f64 || col > cols as f64 {
        return Err(ErrorKind::Ref);
    }
    let (row, col) = (row as usize, col as usize);
    Ok(match table {
        Operand::Area(sheet, a) => {
            // Zero means the whole row or column.
            let r = |i: usize| a.r1 + i as u32 - 1;
            let l = |i: usize| a.c1 + i as u32 - 1;
            Operand::Area(
                sheet,
                Area {
                    r1: if row == 0 { a.r1 } else { r(row) },
                    r2: if row == 0 { a.r2 } else { r(row) },
                    c1: if col == 0 { a.c1 } else { l(col) },
                    c2: if col == 0 { a.c2 } else { l(col) },
                },
            )
        }
        other => Operand::Value(pick(c, &other, row.max(1) - 1, col.max(1) - 1)),
    })
}

fn sumproduct(c: &Context, args: &[Expr]) -> Outcome {
    let c = Context { array: true, ..*c };
    let mut grids: Vec<Grid> = Vec::new();
    let mut shapes = Vec::new();
    for arg in args {
        let operand = c.eval(arg);
        shapes.push(match &operand {
            Operand::Area(_, a) => (a.rows() as usize, a.cols() as usize),
            other => shape(&c, other)?,
        });
        grids.push(c.grid(&operand)?);
    }
    if shapes.windows(2).any(|w| w[0] != w[1]) {
        return Err(ErrorKind::Value);
    }
    // Clipped ranges may differ in length; what is missing is empty and counts as zero.
    let rows = grids.iter().map(Grid::rows).min().unwrap_or(0);
    let cols = grids.iter().map(|g| g.cols).min().unwrap_or(0);
    let mut sum = Sum::default();
    for r in 0..rows {
        for k in 0..cols {
            let mut product = 1.0;
            for grid in &grids {
                product *= match &grid.cells[r * grid.cols + k] {
                    Value::Number(n) => *n,
                    Value::Error(e) => return Err(*e),
                    _ => 0.0,
                };
            }
            sum.add(product);
        }
    }
    Ok(Value::number(sum.value()))
}

fn subtotal(c: &Context, args: &[Expr]) -> Outcome {
    let code = c.value(&args[0]).as_number()? as u32;
    let kind = match code % 100 {
        1 => "AVERAGE",
        2 => "COUNT",
        3 => "COUNTA",
        4 => "MAX",
        5 => "MIN",
        6 => "PRODUCT",
        7 => "STDEV",
        8 => "STDEVP",
        9 => "SUM",
        10 => "VAR",
        11 => "VARP",
        _ => return Err(ErrorKind::Value),
    };
    let (mut n, mut filled, mut error) = (Vec::new(), 0usize, None);
    for arg in &args[1..] {
        let (sheet, area) = area_of(c, arg)?;
        c.source.each(sheet, area, &mut |r, k, v| {
            if v.is_empty()
                || c.source.is_filtered_out(sheet, r)
                || c.source.is_subtotal(sheet, r, k)
            {
                return;
            }
            filled += 1;
            match v {
                Value::Number(x) => n.push(*x),
                Value::Error(e) => {
                    error.get_or_insert(*e);
                }
                _ => {}
            }
        });
    }
    match (kind, error) {
        ("COUNT", _) => Ok(Value::Number(n.len() as f64)),
        ("COUNTA", _) => Ok(Value::Number(filled as f64)),
        (_, Some(e)) => Err(e),
        _ => statistic(kind, n),
    }
}

/// A condition such as `">=5"`, `"<>done"` or `"a*"`.
struct Criterion {
    op: &'static str,
    value: Value,
    pattern: Option<String>,
}

impl Criterion {
    fn new(value: &Value) -> Self {
        let Value::Text(t) = value else {
            let value = if value.is_empty() {
                Value::Number(0.0)
            } else {
                value.clone()
            };
            return Self {
                op: "=",
                value,
                pattern: None,
            };
        };
        let op = ["<=", ">=", "<>", "<", ">", "="]
            .into_iter()
            .find(|o| t.starts_with(o));
        let rest = &t[op.map_or(0, str::len)..];
        let value = match crate::input::parse(rest).0 {
            Value::Text(_) | Value::Empty => Value::text(rest),
            other => other,
        };
        let op = op.unwrap_or("=");
        let pattern = matches!(&value, Value::Text(t) if t.contains(['*', '?', '~']) && matches!(op, "=" | "<>"))
            .then(|| fold(rest));
        Self { op, value, pattern }
    }

    fn matches(&self, v: &Value) -> bool {
        if let Some(pattern) = &self.pattern {
            let hit = matches!(v, Value::Text(t) if wildcard(pattern, &fold(t)));
            return hit == (self.op == "=");
        }
        let blank = matches!(&self.value, Value::Text(t) if t.is_empty());
        if blank {
            let empty = v.is_empty() || matches!(v, Value::Text(t) if t.is_empty());
            return match self.op {
                "=" => empty,
                "<>" => !v.is_empty(),
                _ => false,
            };
        }
        if let Value::Error(e) = &self.value {
            return (matches!(v, Value::Error(o) if o == e)) == (self.op == "=");
        }
        let comparable = same_type(v, &self.value);
        match self.op {
            "=" => comparable && v.equals(&self.value),
            "<>" => !(comparable && v.equals(&self.value)),
            _ if !comparable => false,
            "<" => v.compare(&self.value).is_lt(),
            "<=" => v.compare(&self.value).is_le(),
            ">" => v.compare(&self.value).is_gt(),
            _ => v.compare(&self.value).is_ge(),
        }
    }
}

/// Matches `*`, `?` and the escape `~`. Both texts are already in lower case.
pub fn wildcard(pattern: &str, text: &str) -> bool {
    let mut tokens = Vec::new();
    let mut chars = pattern.chars();
    while let Some(ch) = chars.next() {
        tokens.push(match ch {
            '*' => (None, true),
            '?' => (None, false),
            '~' => (Some(chars.next().unwrap_or('~')), false),
            other => (Some(other), false),
        });
    }
    let text: Vec<char> = text.chars().collect();
    let (mut t, mut p, mut star) = (0, 0, None);
    while t < text.len() {
        match tokens.get(p) {
            Some((None, true)) => {
                star = Some((p, t));
                p += 1;
            }
            Some((wanted, false)) if wanted.is_none_or(|w| w == text[t]) => {
                t += 1;
                p += 1;
            }
            _ => match star {
                Some((sp, st)) => {
                    star = Some((sp, st + 1));
                    p = sp + 1;
                    t = st + 1;
                }
                None => return false,
            },
        }
    }
    tokens[p..].iter().all(|k| k.1)
}

type Condition = ((usize, Area), Criterion);

fn criteria(c: &Context, args: &[Expr], shape: Option<Area>) -> Result<Vec<Condition>, ErrorKind> {
    if !args.len().is_multiple_of(2) {
        return Err(ErrorKind::Value);
    }
    let mut out = Vec::new();
    let mut shape = shape;
    for pair in args.chunks(2) {
        let area = area_of(c, &pair[0])?;
        let expected = *shape.get_or_insert(area.1);
        if (expected.rows(), expected.cols()) != (area.1.rows(), area.1.cols()) {
            return Err(ErrorKind::Value);
        }
        out.push((area, Criterion::new(&c.value(&pair[1]))));
    }
    Ok(out)
}

fn passes(c: &Context, conditions: &[Condition], dr: u32, dc: u32) -> bool {
    conditions
        .iter()
        .all(|((sheet, a), test)| test.matches(&c.source.value(*sheet, a.r1 + dr, a.c1 + dc)))
}

fn conditional(
    c: &Context,
    target: (usize, Area),
    conditions: &[Condition],
) -> Result<Vec<f64>, ErrorKind> {
    let (sheet, area) = target;
    let (mut out, mut error) = (Vec::new(), None);
    c.source.each(sheet, area, &mut |r, k, v| match v {
        Value::Number(n) if passes(c, conditions, r - area.r1, k - area.c1) => out.push(*n),
        Value::Error(e) if passes(c, conditions, r - area.r1, k - area.c1) => {
            error.get_or_insert(*e);
        }
        _ => {}
    });
    error.map_or(Ok(out), Err)
}

fn count_if(c: &Context, conditions: &[Condition]) -> Outcome {
    let area = conditions[0].0.1;
    if let [((sheet, _), test)] = conditions {
        let (mut seen, mut hits) = (0u64, 0u64);
        c.source.each(*sheet, area, &mut |_, _, v| {
            seen += 1;
            hits += u64::from(test.matches(v));
        });
        if test.matches(&Value::Empty) {
            hits += size(area) - seen;
        }
        return Ok(Value::Number(hits as f64));
    }
    // Beyond the used part of every range all cells are empty.
    let (mut rows, mut cols) = (1, 1);
    for ((sheet, a), _) in conditions {
        let used = c.clip(*sheet, *a);
        rows = rows.max(used.rows());
        cols = cols.max(used.cols());
    }
    let mut hits = 0u64;
    for r in 0..rows {
        for k in 0..cols {
            hits += u64::from(passes(c, conditions, r, k));
        }
    }
    if conditions.iter().all(|(_, t)| t.matches(&Value::Empty)) {
        hits += size(area) - u64::from(rows) * u64::from(cols);
    }
    Ok(Value::Number(hits as f64))
}

fn text(t: impl Into<Arc<str>>) -> Outcome {
    let t = t.into();
    // The same limit as a cell.
    if t.chars().count() > 32_767 {
        Err(ErrorKind::Value)
    } else {
        Ok(Value::Text(t))
    }
}

pub fn round_to(n: f64, digits: f64) -> f64 {
    let scale = 10f64.powi(digits.trunc().clamp(-300.0, 300.0) as i32);
    let scaled = n * scale;
    if !scaled.is_finite() {
        return n;
    }
    // Nudge values such as 2.675 that are stored slightly too low.
    let rounded = (scaled.abs() * (1.0 + 4e-16)).round().copysign(n);
    if digits < 0.0 {
        rounded * 10f64.powi(-digits as i32)
    } else {
        rounded / scale
    }
}

fn cut(n: f64, digits: f64, up: bool) -> f64 {
    let scale = 10f64.powi(digits.trunc().clamp(-300.0, 300.0) as i32);
    let scaled = n.abs() * scale;
    let nearest = scaled.round();
    // 1.1 * 10 is a little over 11; that must not round up to 12.
    let whole = if (scaled - nearest).abs() < 1e-9 * scaled.max(1.0) {
        nearest
    } else if up {
        scaled.ceil()
    } else {
        scaled.floor()
    };
    (whole / scale).copysign(n)
}

/// Functions of single values.
fn single(c: &Context, name: &str, v: &[Value]) -> Outcome {
    // Tests and conversions see errors; everything else passes them on.
    let sees_errors = matches!(
        name,
        "ISERROR"
            | "ISERR"
            | "ISNA"
            | "ISBLANK"
            | "ISNUMBER"
            | "ISTEXT"
            | "ISNONTEXT"
            | "ISLOGICAL"
    );
    if !sees_errors && let Some(Value::Error(e)) = v.iter().find(|v| matches!(v, Value::Error(_))) {
        return Err(*e);
    }
    let n = |i: usize| v[i].as_number();
    let opt = |i: usize, default: f64| v.get(i).map_or(Ok(default), Value::as_number);
    let t = |i: usize| v[i].as_text();
    let num = |x: f64| Ok(Value::number(x));
    let flag = |b: bool| Ok(Value::Bool(b));
    let shift = if c.source.date1904() {
        date::SHIFT_1904
    } else {
        0.0
    };
    let day = |i: usize| -> Result<f64, ErrorKind> {
        let serial = n(i)? + shift;
        if (0.0..2_958_466.0).contains(&serial) {
            Ok(serial)
        } else {
            Err(ErrorKind::Num)
        }
    };
    match name {
        "ABS" => num(n(0)?.abs()),
        "SIGN" => num(if n(0)? == 0.0 { 0.0 } else { n(0)?.signum() }),
        "INT" => num(n(0)?.floor()),
        "TRUNC" => num(cut(n(0)?, opt(1, 0.0)?, false)),
        "ROUND" => num(round_to(n(0)?, n(1)?)),
        "ROUNDUP" => num(cut(n(0)?, n(1)?, true)),
        "ROUNDDOWN" => num(cut(n(0)?, n(1)?, false)),
        "MROUND" => {
            let (x, step) = (n(0)?, n(1)?);
            if step == 0.0 {
                return num(0.0);
            }
            if x * step < 0.0 {
                return Err(ErrorKind::Num);
            }
            num((x / step).round() * step)
        }
        "CEILING" | "FLOOR" | "CEILING.MATH" | "FLOOR.MATH" => {
            let (x, step) = (n(0)?, opt(1, 1.0)?);
            if step == 0.0 {
                return if name == "FLOOR" {
                    Err(ErrorKind::Div)
                } else {
                    num(0.0)
                };
            }
            if x > 0.0 && step < 0.0 && !name.ends_with("MATH") {
                return Err(ErrorKind::Num);
            }
            let step = if name.ends_with("MATH") {
                step.abs()
            } else {
                step
            };
            let ratio = x / step;
            let near = ratio.round();
            let whole = if (ratio - near).abs() < 1e-9 {
                near
            } else if name.starts_with('C') {
                ratio.ceil()
            } else {
                ratio.floor()
            };
            num(whole * step)
        }
        "EVEN" | "ODD" => {
            let x = n(0)?;
            let up = x.abs().ceil();
            let wrong = (up % 2.0 != 0.0) == (name == "EVEN");
            num(if wrong { up + 1.0 } else { up }.copysign(x))
        }
        "MOD" => {
            let (a, b) = (n(0)?, n(1)?);
            if b == 0.0 {
                Err(ErrorKind::Div)
            } else {
                num(a - b * (a / b).floor())
            }
        }
        "QUOTIENT" => {
            if n(1)? == 0.0 {
                Err(ErrorKind::Div)
            } else {
                num((n(0)? / n(1)?).trunc())
            }
        }
        "POWER" => num(n(0)?.powf(n(1)?)),
        "SQRT" => num(n(0)?.sqrt()),
        "EXP" => num(n(0)?.exp()),
        "LN" | "LOG10" | "LOG" => {
            let x = n(0)?;
            let base = if name == "LOG" { opt(1, 10.0)? } else { 10.0 };
            if x <= 0.0 || base <= 0.0 {
                return Err(ErrorKind::Num);
            }
            num(match name {
                "LN" => x.ln(),
                _ if base == 10.0 => x.log10(),
                _ if base == 1.0 => return Err(ErrorKind::Div),
                _ => x.ln() / base.ln(),
            })
        }
        "PI" => num(std::f64::consts::PI),
        "SIN" => num(n(0)?.sin()),
        "COS" => num(n(0)?.cos()),
        "TAN" => num(n(0)?.tan()),
        "ASIN" => num(n(0)?.asin()),
        "ACOS" => num(n(0)?.acos()),
        "ATAN" => num(n(0)?.atan()),
        "ATAN2" => {
            if n(0)? == 0.0 && n(1)? == 0.0 {
                Err(ErrorKind::Div)
            } else {
                num(n(1)?.atan2(n(0)?))
            }
        }
        "SINH" => num(n(0)?.sinh()),
        "COSH" => num(n(0)?.cosh()),
        "TANH" => num(n(0)?.tanh()),
        "DEGREES" => num(n(0)?.to_degrees()),
        "RADIANS" => num(n(0)?.to_radians()),
        "FACT" => {
            let x = n(0)?.trunc();
            if (0.0..171.0).contains(&x) {
                num((1..=x as u32).map(f64::from).product())
            } else {
                Err(ErrorKind::Num)
            }
        }
        "COMBIN" => {
            let (total, chosen) = (n(0)?.trunc(), n(1)?.trunc());
            if chosen < 0.0 || total < chosen {
                return Err(ErrorKind::Num);
            }
            let k = chosen.min(total - chosen);
            if k > 1e6 {
                return Err(ErrorKind::Num);
            }
            num((0..k as u64)
                .fold(1.0, |r, i| r * (total - i as f64) / (i as f64 + 1.0))
                .round())
        }
        "RAND" => num(c.source.random()),
        "RANDBETWEEN" => {
            let (low, high) = (n(0)?.ceil(), n(1)?.floor());
            if low > high {
                Err(ErrorKind::Num)
            } else {
                num(low + (c.source.random() * (high - low + 1.0)).floor())
            }
        }
        "NOT" => flag(!v[0].as_bool()?),
        "TRUE" => flag(true),
        "FALSE" => flag(false),
        "NA" => Err(ErrorKind::Na),
        "N" => Ok(match &v[0] {
            Value::Number(_) => v[0].clone(),
            Value::Bool(b) => Value::Number(f64::from(u8::from(*b))),
            _ => Value::Number(0.0),
        }),
        "T" => Ok(if matches!(v[0], Value::Text(_)) {
            v[0].clone()
        } else {
            Value::text("")
        }),
        "ISBLANK" => flag(v[0].is_empty()),
        "ISNUMBER" => flag(matches!(v[0], Value::Number(_))),
        "ISTEXT" => flag(matches!(v[0], Value::Text(_))),
        "ISNONTEXT" => flag(!matches!(v[0], Value::Text(_))),
        "ISLOGICAL" => flag(matches!(v[0], Value::Bool(_))),
        "ISERROR" => flag(matches!(v[0], Value::Error(_))),
        "ISERR" => flag(matches!(v[0], Value::Error(e) if e != ErrorKind::Na)),
        "ISNA" => flag(matches!(v[0], Value::Error(ErrorKind::Na))),
        "ISEVEN" => flag(n(0)?.trunc() % 2.0 == 0.0),
        "ISODD" => flag(n(0)?.trunc() % 2.0 != 0.0),
        "LEN" => num(t(0)?.chars().count() as f64),
        "LEFT" | "RIGHT" => {
            let (s, count) = (t(0)?, opt(1, 1.0)?);
            if count < 0.0 {
                return Err(ErrorKind::Value);
            }
            let total = s.chars().count();
            let count = (count as usize).min(total);
            let skip = if name == "LEFT" { 0 } else { total - count };
            text(s.chars().skip(skip).take(count).collect::<String>())
        }
        "MID" => {
            let (start, count) = (n(1)?, n(2)?);
            if start < 1.0 || count < 0.0 {
                return Err(ErrorKind::Value);
            }
            text(
                t(0)?
                    .chars()
                    .skip(start as usize - 1)
                    .take(count as usize)
                    .collect::<String>(),
            )
        }
        "UPPER" => text(t(0)?.to_uppercase()),
        "LOWER" => text(t(0)?.to_lowercase()),
        "PROPER" => {
            let mut start = true;
            let mut out = String::new();
            for ch in t(0)?.chars() {
                if start {
                    out.extend(ch.to_uppercase())
                } else {
                    out.extend(ch.to_lowercase())
                }
                start = !ch.is_alphabetic();
            }
            text(out)
        }
        "TRIM" => text(
            t(0)?
                .split(' ')
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" "),
        ),
        "CLEAN" => text(t(0)?.chars().filter(|ch| *ch >= ' ').collect::<String>()),
        "CONCATENATE" => {
            let mut out = String::new();
            for value in v {
                out.push_str(&value.as_text()?);
            }
            text(out)
        }
        "FIND" | "SEARCH" => {
            let (mut wanted, mut within) = (t(0)?.to_string(), t(1)?.to_string());
            let start = opt(2, 1.0)?;
            let total = within.chars().count();
            if start < 1.0 || start as usize > total + 1 {
                return Err(ErrorKind::Value);
            }
            let skip = start as usize - 1;
            if name == "SEARCH" {
                (wanted, within) = (fold(&wanted), fold(&within));
            }
            let chars: Vec<char> = within.chars().collect();
            let special = name == "SEARCH" && wanted.contains(['*', '?', '~']);
            let hit = |i: usize| {
                let rest: String = chars[i.min(chars.len())..].iter().collect();
                if special {
                    wildcard(&format!("{wanted}*"), &rest)
                } else {
                    rest.starts_with(&wanted)
                }
            };
            (skip..=chars.len())
                .find(|i| hit(*i))
                .map_or(Err(ErrorKind::Value), |i| num(i as f64 + 1.0))
        }
        "SUBSTITUTE" => {
            let (s, old, new) = (t(0)?, t(1)?, t(2)?);
            if old.is_empty() {
                return Ok(Value::Text(s));
            }
            let Some(which) = v.get(3) else {
                return text(s.replace(&*old, &new));
            };
            let which = which.as_number()?;
            if which < 1.0 {
                return Err(ErrorKind::Value);
            }
            match s.match_indices(&*old).nth(which as usize - 1) {
                Some((i, _)) => text(format!("{}{new}{}", &s[..i], &s[i + old.len()..])),
                None => Ok(Value::Text(s)),
            }
        }
        "REPLACE" => {
            let (s, start, count) = (t(0)?, n(1)?, n(2)?);
            if start < 1.0 || count < 0.0 {
                return Err(ErrorKind::Value);
            }
            let start = start as usize - 1;
            let head: String = s.chars().take(start).collect();
            let tail: String = s
                .chars()
                .skip(start.saturating_add(count as usize))
                .collect();
            text(format!("{head}{}{tail}", t(3)?))
        }
        "REPT" => {
            let (s, count) = (t(0)?, n(1)?);
            if count < 0.0 || count * s.len() as f64 > 131_068.0 {
                return Err(ErrorKind::Value);
            }
            text(s.repeat(count as usize))
        }
        "EXACT" => flag(t(0)? == t(1)?),
        "CHAR" | "UNICHAR" => {
            let code = n(0)?;
            let max = if name == "CHAR" { 255.0 } else { 1_114_111.0 };
            if !(1.0..=max).contains(&code) {
                return Err(ErrorKind::Value);
            }
            char::from_u32(code as u32).map_or(Err(ErrorKind::Value), |ch| text(ch.to_string()))
        }
        "CODE" | "UNICODE" => t(0)?
            .chars()
            .next()
            .map_or(Err(ErrorKind::Value), |ch| num(f64::from(u32::from(ch)))),
        "VALUE" => match &v[0] {
            Value::Text(s) => match crate::input::parse(s.trim()).0 {
                Value::Number(x) => num(x),
                _ => Err(ErrorKind::Value),
            },
            other => num(other.as_number()?),
        },
        "TEXT" => {
            let format = t(1)?;
            let value = match &v[0] {
                Value::Text(s) => match crate::input::parse(s).0 {
                    number @ Value::Number(_) => number,
                    _ => v[0].clone(),
                },
                other => other.clone(),
            };
            text(crate::numfmt::format(&value, &format, c.source.date1904()).text)
        }
        "TODAY" => num(c.source.now().floor() - shift),
        "NOW" => num(c.source.now() - shift),
        "DATE" => {
            let (mut y, m, d) = (n(0)?.trunc(), n(1)?.trunc(), n(2)?.trunc());
            if (0.0..1900.0).contains(&y) {
                y += 1900.0;
            }
            if !(0.0..10_000.0).contains(&y) || m.abs() > 1e5 || d.abs() > 1e7 {
                return Err(ErrorKind::Num);
            }
            let serial = date::serial(y as i64, m as i64, d as i64) - shift;
            if serial < 0.0 {
                Err(ErrorKind::Num)
            } else {
                num(serial)
            }
        }
        "DATEVALUE" => match crate::input::parse(&t(0)?) {
            (Value::Number(x), Some(_)) => num(x.floor() - shift),
            _ => Err(ErrorKind::Value),
        },
        "TIME" => {
            let seconds = n(0)?.trunc() * 3600.0 + n(1)?.trunc() * 60.0 + n(2)?.trunc();
            if seconds < 0.0 {
                Err(ErrorKind::Num)
            } else {
                num((seconds / 86_400.0).fract())
            }
        }
        "YEAR" => num(date::civil(day(0)?).0 as f64),
        "MONTH" => num(f64::from(date::civil(day(0)?).1)),
        "DAY" => num(f64::from(date::civil(day(0)?).2)),
        "HOUR" | "MINUTE" | "SECOND" => {
            let seconds = (day(0)?.fract() * 86_400.0).round() as u32 % 86_400;
            num(f64::from(match name {
                "HOUR" => seconds / 3600,
                "MINUTE" => seconds / 60 % 60,
                _ => seconds % 60,
            }))
        }
        "WEEKDAY" => {
            let w = date::weekday(day(0)?);
            num(f64::from(match opt(1, 1.0)? as i64 {
                1 | 17 => w + 1,
                2 | 11 => (w + 6) % 7 + 1,
                3 => (w + 6) % 7,
                k @ 12..=16 => (w + 7 - (k as u32 - 10)) % 7 + 1,
                _ => return Err(ErrorKind::Num),
            }))
        }
        "WEEKNUM" => {
            let d = day(0)?.floor();
            let (y, _, _) = date::civil(d);
            let first = match opt(1, 1.0)? as i64 {
                1 | 17 => 0,
                2 | 11 => 1,
                k @ 12..=16 => k as u32 - 10,
                21 => {
                    // ISO week: the week of the Thursday.
                    let thursday = d + 3.0 - f64::from((date::weekday(d) + 6) % 7);
                    let start = date::serial(date::civil(thursday).0, 1, 1);
                    return num(((thursday - start) / 7.0).floor() + 1.0);
                }
                _ => return Err(ErrorKind::Num),
            };
            let start = date::serial(y, 1, 1);
            let offset = f64::from((date::weekday(start) + 7 - first) % 7);
            num(((d - start + offset) / 7.0).floor() + 1.0)
        }
        "EDATE" => num(date::add_months(day(0)?, n(1)?.trunc() as i64) - shift),
        "EOMONTH" => {
            let (y, m, _) = date::civil(day(0)?);
            num(date::serial(y, i64::from(m) + n(1)?.trunc() as i64 + 1, 0) - shift)
        }
        "DAYS" => num(n(0)?.floor() - n(1)?.floor()),
        "DATEDIF" => {
            let (a, b) = (day(0)?.floor(), day(1)?.floor());
            if a > b {
                return Err(ErrorKind::Num);
            }
            let ((y1, m1, d1), (y2, m2, d2)) = (date::civil(a), date::civil(b));
            let months = (y2 - y1) * 12 + i64::from(m2) - i64::from(m1) - i64::from(d2 < d1);
            num(match t(2)?.to_ascii_uppercase().as_str() {
                "D" => b - a,
                "M" => months as f64,
                "Y" => (months / 12) as f64,
                "YM" => (months % 12) as f64,
                "MD" => b - date::add_months(a, months),
                "YD" => b - date::add_months(a, months / 12 * 12),
                _ => return Err(ErrorKind::Num),
            })
        }
        "PMT" | "FV" | "PV" | "NPER" => {
            let (rate, b, d) = (n(0)?, n(1)?, n(2)?);
            let (e, due) = (opt(3, 0.0)?, if opt(4, 0.0)? != 0.0 { 1.0 } else { 0.0 });
            let growth = |periods: f64| (1.0 + rate).powf(periods);
            let factor = 1.0 + rate * due;
            num(match (name, rate == 0.0) {
                ("PMT", _) if b == 0.0 => return Err(ErrorKind::Num),
                ("PMT", true) => -(d + e) / b,
                ("PMT", false) => -(d * growth(b) + e) * rate / (factor * (growth(b) - 1.0)),
                ("FV", true) => -(e + d * b),
                ("FV", false) => -(e * growth(b) + d * factor * (growth(b) - 1.0) / rate),
                ("PV", true) => -(e + d * b),
                ("PV", false) => -(e + d * factor * (growth(b) - 1.0) / rate) / growth(b),
                (_, true) if b == 0.0 => return Err(ErrorKind::Num),
                (_, true) => -(d + e) / b,
                (_, false) => {
                    let k = b * factor / rate;
                    ((k - e) / (d + k)).ln() / (1.0 + rate).ln()
                }
            })
        }
        _ => Err(ErrorKind::Name),
    }
}

fn irr(flows: &[f64], guess: f64) -> Outcome {
    if !(flows.iter().any(|f| *f > 0.0) && flows.iter().any(|f| *f < 0.0)) {
        return Err(ErrorKind::Num);
    }
    let mut rate = guess;
    for _ in 0..100 {
        let (mut value, mut slope) = (0.0, 0.0);
        for (i, flow) in flows.iter().enumerate() {
            let i = i as f64;
            value += flow / (1.0 + rate).powf(i);
            slope -= i * flow / (1.0 + rate).powf(i + 1.0);
        }
        let next = rate - value / slope;
        if !next.is_finite() || next <= -1.0 {
            return Err(ErrorKind::Num);
        }
        if (next - rate).abs() < 1e-10 {
            return Ok(Value::number(next));
        }
        rate = next;
    }
    Err(ErrorKind::Num)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_sorted_and_separate() {
        assert!(TABLE.is_sorted_by(|a, b| a.0 < b.0));
        assert!(ELSEWHERE.is_sorted_by(|a, b| a < b));
        assert!(TABLE.iter().all(|e| !is_known_elsewhere(e.0)));
    }

    #[test]
    fn wildcards() {
        for (pattern, text, hit) in [
            ("a*c", "abc", true),
            ("a*c", "abd", false),
            ("*b*", "abc", true),
            ("a?c", "abc", true),
            ("a~*", "a*", true),
            ("a~*", "ab", false),
            ("*", "", true),
            ("", "a", false),
            ("*a*b", "xaab", true),
        ] {
            assert_eq!(wildcard(pattern, text), hit, "{pattern} {text}");
        }
    }

    #[test]
    fn rounding_matches_what_people_see() {
        assert_eq!(round_to(2.675, 2.0), 2.68);
        assert_eq!(round_to(-1.005, 2.0), -1.01);
        assert_eq!(round_to(1250.0, -2.0), 1300.0);
        assert_eq!(cut(1.1, 1.0, true), 1.1);
        assert_eq!(cut(-3.19, 1.0, false), -3.1);
    }
}
