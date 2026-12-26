//! Unit conversions. Models use points; millimetres are used for pages.

pub const EMU_PER_POINT: f64 = 12_700.0;

pub fn emu_to_pt(emu: f64) -> f64 {
    round2(emu / EMU_PER_POINT)
}

pub fn pt_to_emu(pt: f64) -> i64 {
    (pt * EMU_PER_POINT).round() as i64
}

pub fn twips_to_pt(twips: f64) -> f64 {
    round2(twips / 20.0)
}

pub fn pt_to_twips(pt: f64) -> i64 {
    (pt * 20.0).round() as i64
}

pub fn twips_to_mm(twips: f64) -> f64 {
    round2(twips / 1440.0 * 25.4)
}

pub fn mm_to_twips(mm: f64) -> i64 {
    (mm / 25.4 * 1440.0).round() as i64
}

pub fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}
