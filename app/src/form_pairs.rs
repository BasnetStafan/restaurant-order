//! Pair-preserving form bodies (W5). Multi-select option
//! groups submit repeated `opt_<group_id>` fields (one per
//! checked value); the codebase's usual
//! `Form<HashMap<String, String>>` collapses repeats and
//! would silently drop picks, so the three add-to-cart
//! handlers parse the raw body here instead. Single-value
//! fields read first-match, the same value the map held
//! for every field those handlers use.

/// One parsed urlencoded form body: ordered pairs.
pub struct FormPairs(Vec<(String, String)>);

impl FormPairs {
    /// Parses an `application/x-www-form-urlencoded` body.
    pub fn parse(body: &[u8]) -> FormPairs {
        FormPairs(
            form_urlencoded::parse(body)
                .map(|(name, value)| (name.into_owned(), value.into_owned()))
                .collect(),
        )
    }

    /// The first value of a field, when present.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The chosen option value ids: every `opt_<group_id>`
    /// field contributes its value (radios one, checkboxes
    /// many). Unparseable values are skipped; the service
    /// refuses picks no group covers.
    pub fn option_value_ids(&self) -> Vec<i64> {
        self.0
            .iter()
            .filter(|(key, _)| key.starts_with("opt_"))
            .filter_map(|(_, value)| value.parse().ok())
            .collect()
    }
}
