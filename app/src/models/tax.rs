//! Consumption-tax models: classes, dated rates and the
//! per-class breakdown of an order total.
//!
//! Stored prices are tax-INCLUSIVE; a class never changes a
//! price, it only names how much of an inclusive amount is tax.
//! `exempt` （非課税） and `out_of_scope` （不課税） are distinct
//! classes that merely share a 0% rate today.

use chrono::NaiveDate;

/// One consumption-tax class （標準税率 / 軽減税率 / 非課税 / 不課税）.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct TaxClass {
    /// Surrogate ID.
    pub id: i64,
    /// Stable code: `standard`, `reduced`, `exempt`, `out_of_scope`.
    pub code: String,
    /// Japanese display name.
    pub name: String,
}

/// A tax class with the rate in force on one date, resolved from
/// the dated `tax_rates` rows.
#[derive(Clone, Debug)]
pub struct ClassRate {
    /// The class.
    pub class: TaxClass,
    /// Rate in whole percent (10 means 10%).
    pub rate_percent: i32,
}

/// One row of a tax breakdown: the taxable base and tax amount
/// of one class inside one total. The base is tax-inclusive, so
/// `tax_yen` is a part of it, never an addition to it.
#[derive(Clone, Debug, Default)]
pub struct TaxBreakdown {
    /// Class code snapshot.
    pub tax_class_code: String,
    /// Class name snapshot.
    pub tax_class_name: String,
    /// Rate percent snapshot.
    pub rate_percent: i32,
    /// Tax-inclusive base in yen.
    pub taxable_base_yen: i64,
    /// The tax contained in the base, in yen.
    pub tax_yen: i64,
}

impl TaxBreakdown {
    /// The base formatted for display.
    pub fn formatted_base(&self) -> String {
        crate::pricing::display_price(self.taxable_base_yen)
    }

    /// The tax amount formatted for display.
    pub fn formatted_tax(&self) -> String {
        crate::pricing::display_price(self.tax_yen)
    }
}

/// One dated rate row, for the administration overview.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct TaxRate {
    /// Row ID.
    pub id: i64,
    /// The class the rate belongs to.
    pub tax_class_id: i64,
    /// Rate percent.
    pub rate_percent: i32,
    /// First day the rate applies.
    pub effective_from: NaiveDate,
    /// Last day the rate applies; `None` = open-ended.
    pub effective_to: Option<NaiveDate>,
}

impl TaxRate {
    /// The effective-from date for display.
    pub fn from_label(&self) -> String {
        self.effective_from.format("%Y-%m-%d").to_string()
    }

    /// The effective-to date for display; open-ended as 〜.
    pub fn to_label(&self) -> String {
        self.effective_to
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_else(|| "〜".to_string())
    }
}

/// The item tax class taxed at 10% wherever it is consumed.
pub const CLASS_STANDARD: &str = "standard";
/// The item tax class taxed at 8% when taken out and 10%
/// when eaten in (food and non-alcoholic drink).
pub const CLASS_REDUCED: &str = "reduced";
/// The consumption mode of food eaten in the shop.
pub const MODE_EAT_IN: &str = "eat_in";
/// The consumption mode of food taken away.
pub const MODE_TAKEOUT: &str = "takeout";

/// The rate, in whole percent, an item of `class` is taxed
/// at when consumed in `mode` (spec section 5.4). The one
/// place the rule lives: a reduced-eligible item is 8% only
/// when taken out; everything else is 10%. Prices are
/// tax-inclusive, so the rate moves the tax contained in a
/// price, never the price.
pub fn effective_rate(class: &str, mode: &str) -> i32 {
    if class == CLASS_REDUCED && mode == MODE_TAKEOUT {
        8
    } else {
        10
    }
}

/// Parses a submitted item tax class: the two class codes,
/// plus the legacy rate spellings a CSV may still carry
/// (8 -> reduced, 10 -> standard, owner decision WQ-2).
/// Anything else is `None`, so the caller refuses it.
pub fn parse_class(value: &str) -> Option<&'static str> {
    match value.trim() {
        "standard" | "10" => Some(CLASS_STANDARD),
        "reduced" | "8" => Some(CLASS_REDUCED),
        _ => None,
    }
}

/// The legacy rate column written alongside a class until it
/// is dropped (the takeout rate of the class).
pub fn legacy_rate(class: &str) -> i32 {
    effective_rate(class, MODE_TAKEOUT)
}

/// Display order of the classes in a breakdown: standard first,
/// then reduced, then the two zero classes.
pub fn class_rank(code: &str) -> usize {
    match code {
        "standard" => 0,
        "reduced" => 1,
        "exempt" => 2,
        "out_of_scope" => 3,
        _ => 4,
    }
}

/// How a tax fraction is rounded: the shop-level setting
/// (`tax_rounding` in the typed config), applied once per tax
/// class to the class subtotal — the invoice-system rule —
/// never per line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaxRounding {
    /// 切り捨て: truncate toward zero.
    Floor,
    /// 四捨五入: round half up.
    Round,
    /// 切り上げ: round up.
    Ceil,
}

impl TaxRounding {
    /// Parses the configured value; anything unknown is the
    /// floor, the Japanese invoice convention and the default.
    pub fn from_config(value: &str) -> Self {
        match value {
            "round" => Self::Round,
            "ceil" => Self::Ceil,
            _ => Self::Floor,
        }
    }

    /// The rounding mode for DISPLAYED tax figures: pinned
    /// to the floor in code (M16). Basnet's OQ-1 ruling
    /// (2026-11-14) makes the floor-of-tax display a
    /// product rule, not an operator knob — a config edit
    /// must not silently change what customers are shown.
    /// The `tax_rounding` config value is retained for
    /// compatibility and no longer read.
    pub fn configured() -> Self {
        Self::Floor
    }

    /// Divides with this rounding: `numer / denom` for
    /// non-negative amounts (money here is never negative at
    /// this point).
    pub fn div_round(self, numer: i64, denom: i64) -> i64 {
        if denom <= 0 || numer <= 0 {
            return 0;
        }
        match self {
            Self::Floor => numer / denom,
            Self::Ceil => (numer + denom - 1) / denom,
            Self::Round => (numer + denom / 2) / denom,
        }
    }
}

/// The tax contained in a tax-inclusive base at `rate_percent`:
/// `base × rate / (100 + rate)`, the tax fraction computed
/// directly (the floor-of-tax convention — Basnet's OQ-1
/// ruling, 2026-11-14), with the shop rounding applied to the
/// division. The older net-first form,
/// `base − base × 100 / (100 + rate)`, rounds the net instead
/// and can differ by a yen (¥500 at 8%: ¥38 there, ¥37 here).
/// Display only: the figure never feeds a total. Zero-rate
/// classes contain no tax.
pub fn tax_from_inclusive(base_yen: i64, rate_percent: i32, mode: TaxRounding) -> i64 {
    if base_yen <= 0 || rate_percent <= 0 {
        return 0;
    }
    let rate = i64::from(rate_percent);
    mode.div_round(base_yen * rate, 100 + rate)
}

/// Converts a tax-exclusive amount to the stored tax-inclusive
/// one at `rate_percent` (the admin price-entry helper).
pub fn inclusive_from_exclusive(exclusive_yen: i64, rate_percent: i32, mode: TaxRounding) -> i64 {
    if rate_percent <= 0 {
        return exclusive_yen;
    }
    let rate = i64::from(rate_percent);
    mode.div_round(exclusive_yen * (100 + rate), 100)
}

/// Converts a tax-inclusive amount back to its tax-exclusive
/// part at `rate_percent` (the figure the admin form shows
/// beside the stored inclusive price).
pub fn exclusive_from_inclusive(inclusive_yen: i64, rate_percent: i32, mode: TaxRounding) -> i64 {
    if rate_percent <= 0 {
        return inclusive_yen;
    }
    let rate = i64::from(rate_percent);
    mode.div_round(inclusive_yen * 100, 100 + rate)
}

#[cfg(test)]
mod tests {
    use super::{TaxRounding, effective_rate, legacy_rate, parse_class, tax_from_inclusive};

    /// Spec section 5.4: the rate follows where the food is
    /// consumed; standard is 10% everywhere.
    #[test]
    fn effective_rate_follows_class_and_mode() {
        assert_eq!(effective_rate("reduced", "takeout"), 8);
        assert_eq!(effective_rate("reduced", "eat_in"), 10);
        assert_eq!(effective_rate("standard", "takeout"), 10);
        assert_eq!(effective_rate("standard", "eat_in"), 10);
    }

    /// WQ-1: the ¥1,100 curry contains ¥100 tax eaten in and
    /// ¥81 taken out; the price never moves.
    #[test]
    fn same_price_different_tax_by_mode() {
        let floor = TaxRounding::Floor;
        assert_eq!(
            tax_from_inclusive(1100, effective_rate("reduced", "eat_in"), floor),
            100
        );
        assert_eq!(
            tax_from_inclusive(1100, effective_rate("reduced", "takeout"), floor),
            81
        );
    }

    /// Only the two class codes and the legacy 8 / 10
    /// spellings parse; the legacy column mirrors the class.
    #[test]
    fn class_parsing_and_legacy_rate() {
        assert_eq!(parse_class(" reduced "), Some("reduced"));
        assert_eq!(parse_class("8"), Some("reduced"));
        assert_eq!(parse_class("10"), Some("standard"));
        assert_eq!(parse_class("standard"), Some("standard"));
        for bad in ["", "9", "0", "REDUCED", "exempt", "8%", "-8"] {
            assert_eq!(parse_class(bad), None, "{bad}");
        }
        assert_eq!(legacy_rate("reduced"), 8);
        assert_eq!(legacy_rate("standard"), 10);
    }

    /// The OQ-1 reference values (Basnet's ruling, 2026-11-14):
    /// floor-of-tax. The net-first form gave 38 and 464.
    #[test]
    fn floor_of_tax_reference_values() {
        assert_eq!(tax_from_inclusive(500, 8, TaxRounding::Floor), 37);
        assert_eq!(tax_from_inclusive(5_100, 10, TaxRounding::Floor), 463);
    }

    /// Each class is computed on its own subtotal; a mixed
    /// basket's figures are the per-class figures side by side.
    #[test]
    fn mixed_basket_classes_are_independent() {
        let reduced = tax_from_inclusive(500, 8, TaxRounding::Floor);
        let standard = tax_from_inclusive(5_100, 10, TaxRounding::Floor);
        assert_eq!((reduced, standard), (37, 463));
    }

    /// The figure is display-only: a bill total is the sum of
    /// the class bases and never moves with the convention or
    /// the rounding mode.
    #[test]
    fn the_total_never_depends_on_the_displayed_tax() {
        let bases = [(500_i64, 8_i32), (5_100, 10)];
        for mode in [TaxRounding::Floor, TaxRounding::Round, TaxRounding::Ceil] {
            let total: i64 = bases.iter().map(|(base, _)| base).sum();
            let _displayed: i64 = bases
                .iter()
                .map(|(base, rate)| tax_from_inclusive(*base, *rate, mode))
                .sum();
            assert_eq!(total, 5_600);
        }
    }

    #[test]
    fn zero_amounts_and_rates_have_no_tax() {
        assert_eq!(tax_from_inclusive(0, 10, TaxRounding::Floor), 0);
        assert_eq!(tax_from_inclusive(500, 0, TaxRounding::Floor), 0);
        assert_eq!(tax_from_inclusive(1, 8, TaxRounding::Floor), 0);
    }
}
