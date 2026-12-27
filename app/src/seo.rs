//! Homepage search and sharing data
//! (docs/workbooks/WORKBOOK_HOMEPAGE_SEO.md): the head tags,
//! the structured data, robots.txt and the sitemap. Homepage
//! only; every word is shop data or the text catalogue.

use axum::http::header;
use axum::response::IntoResponse;
use serde_json::{Map, Value, json};

use crate::config::CONFIG;

/// The longest description, in characters: about what a search
/// result shows (Japanese characters are twice as wide).
const DESCRIPTION_MAX_EN: usize = 160;
const DESCRIPTION_MAX_JA: usize = 120;

/// What the shop has filled in, in the page's language. Empty
/// strings are "not set".
pub struct HomeFacts<'a> {
    /// The shop's display name.
    pub shop_name: &'a str,
    /// The homepage tagline.
    pub tagline: &'a str,
    /// The homepage story.
    pub story: &'a str,
    /// Visible category names, in menu order.
    pub categories: Vec<&'a str>,
    /// Street address, as displayed.
    pub address: &'a str,
    /// Phone number, as displayed.
    pub phone: &'a str,
    /// The maps link.
    pub map_link: Option<&'a str>,
    /// The page's main picture (a site path).
    pub image: Option<&'a str>,
    /// Lowest and highest visible dish price in yen.
    pub prices: Option<(i64, i64)>,
}

/// The homepage's head tags.
pub struct HomeSeo {
    /// Page title.
    pub title: String,
    /// Search result and sharing description.
    pub description: String,
    /// The official address of this language's page.
    pub canonical: String,
    /// The Japanese page's address (also the default one).
    pub url_ja: String,
    /// The English page's address.
    pub url_en: String,
    /// Absolute address of the sharing picture.
    pub image: String,
    /// Structured data, safe inside a script element.
    pub json_ld: String,
    /// Search Console ownership token; empty adds no tag.
    pub google_verification: String,
}

/// The two homepage addresses (Japanese, English) on a base.
fn home_urls(base: &str) -> (String, String) {
    let base = base.trim_end_matches('/');
    (format!("{base}/"), format!("{base}/?lang=en"))
}

/// Collapses white space and cuts to `max` characters, marking
/// a cut with an ellipsis.
fn shorten(text: &str, max: usize) -> String {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= max {
        return clean;
    }
    let cut: String = clean.chars().take(max - 1).collect();
    format!("{}…", cut.trim_end())
}

/// Builds the homepage's head data for the configured address.
pub fn home(facts: &HomeFacts, en: bool, t: &crate::customer_text::UiText) -> HomeSeo {
    build(
        facts,
        en,
        t,
        &CONFIG.public_base_url,
        &CONFIG.google_site_verification,
    )
}

fn build(
    facts: &HomeFacts,
    en: bool,
    t: &crate::customer_text::UiText,
    base: &str,
    google_verification: &str,
) -> HomeSeo {
    let (url_ja, url_en) = home_urls(base);
    let canonical = if en { url_en.clone() } else { url_ja.clone() };
    let tagline = if facts.tagline.is_empty() {
        t.seo_title_default
    } else {
        facts.tagline
    };
    let description = if !facts.story.is_empty() {
        facts.story.to_string()
    } else if !facts.categories.is_empty() {
        t.seo_description_menu
            .replace("{shop}", facts.shop_name)
            .replace("{menu}", &facts.categories.join(t.seo_list_separator))
    } else {
        format!("{} | {tagline}", facts.shop_name)
    };
    let description = shorten(
        &description,
        if en {
            DESCRIPTION_MAX_EN
        } else {
            DESCRIPTION_MAX_JA
        },
    );
    let image = format!(
        "{}{}",
        base.trim_end_matches('/'),
        facts.image.unwrap_or("/assets/images/logo.png")
    );

    let mut data = Map::new();
    let mut set = |key: &str, value: Value| {
        data.insert(key.to_string(), value);
    };
    set("@context", json!("https://schema.org"));
    set("@type", json!("Restaurant"));
    set("@id", json!(format!("{url_ja}#restaurant")));
    set("name", json!(facts.shop_name));
    set("url", json!(canonical));
    set("image", json!(image));
    set("description", json!(description));
    if !facts.address.is_empty() {
        set(
            "address",
            json!({"@type": "PostalAddress", "streetAddress": facts.address, "addressCountry": "JP"}),
        );
    }
    if !facts.phone.is_empty() {
        set("telephone", json!(facts.phone));
    }
    if let Some(link) = facts.map_link {
        set("hasMap", json!(link));
    }
    if let Some((low, high)) = facts.prices {
        let low_label = crate::pricing::display_price(low);
        set(
            "priceRange",
            json!(if low == high {
                low_label
            } else {
                format!("{low_label}–{}", crate::pricing::display_price(high))
            }),
        );
    }
    if !facts.categories.is_empty() {
        set("hasMenu", json!(format!("{canonical}#menu")));
    }

    HomeSeo {
        title: format!("{} | {tagline}", facts.shop_name),
        description,
        canonical,
        url_ja,
        url_en,
        image,
        // "<" never appears raw, so shop text cannot close the
        // script element.
        json_ld: Value::Object(data).to_string().replace('<', "\\u003c"),
        google_verification: google_verification.trim().to_string(),
    }
}

/// GET /robots.txt — crawling is open; names the sitemap.
pub async fn robots() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        format!(
            "User-agent: *\nAllow: /\n\nSitemap: {}/sitemap.xml\n",
            CONFIG.public_base_url.trim_end_matches('/')
        ),
    )
}

/// GET /sitemap.xml — the homepage in its two languages.
pub async fn sitemap() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        sitemap_xml(&CONFIG.public_base_url),
    )
}

fn sitemap_xml(base: &str) -> String {
    let base = base
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;");
    let (ja, en) = home_urls(&base);
    let alternates = format!(
        "    <xhtml:link rel=\"alternate\" hreflang=\"ja\" href=\"{ja}\"/>\n\
         \x20   <xhtml:link rel=\"alternate\" hreflang=\"en\" href=\"{en}\"/>\n\
         \x20   <xhtml:link rel=\"alternate\" hreflang=\"x-default\" href=\"{ja}\"/>\n"
    );
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" \
         xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n\
         \x20 <url>\n    <loc>{ja}</loc>\n{alternates}  </url>\n\
         \x20 <url>\n    <loc>{en}</loc>\n{alternates}  </url>\n\
         </urlset>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> HomeFacts<'static> {
        HomeFacts {
            shop_name: "Timmur",
            tagline: "",
            story: "",
            categories: vec!["Momo", "Curry"],
            address: "",
            phone: "",
            map_link: None,
            image: None,
            prices: None,
        }
    }

    fn page(facts: &HomeFacts, en: bool) -> HomeSeo {
        let t = crate::customer_text::texts(en);
        build(facts, en, &t, "https://shop.example/", "")
    }

    #[test]
    fn addresses_follow_the_language() {
        let ja = page(&facts(), false);
        let en = page(&facts(), true);
        assert_eq!(ja.canonical, "https://shop.example/");
        assert_eq!(en.canonical, "https://shop.example/?lang=en");
        assert_eq!((ja.url_ja, ja.url_en), (en.url_ja, en.url_en));
        assert_eq!(ja.image, "https://shop.example/assets/images/logo.png");
    }

    #[test]
    fn unset_facts_are_left_out() {
        let data: Value = serde_json::from_str(&page(&facts(), true).json_ld).unwrap();
        assert_eq!(data["name"], "Timmur");
        for key in ["address", "telephone", "hasMap", "priceRange"] {
            assert!(data.get(key).is_none(), "{key}");
        }
    }

    #[test]
    fn set_facts_are_used_and_cannot_close_the_script() {
        let mut f = facts();
        f.tagline = "Nepali kitchen";
        f.story = "</script><b>story";
        f.address = "1-1 Suite";
        f.prices = Some((350, 1300));
        let seo = page(&f, true);
        assert_eq!(seo.title, "Timmur | Nepali kitchen");
        assert!(!seo.json_ld.contains('<'));
        let data: Value = serde_json::from_str(&seo.json_ld).unwrap();
        assert_eq!(data["description"], "</script><b>story");
        assert_eq!(data["address"]["streetAddress"], "1-1 Suite");
        assert!(data["priceRange"].as_str().unwrap().contains("1,300"));
    }

    #[test]
    fn descriptions_are_cut_by_character() {
        let long = "あ".repeat(500);
        let mut f = facts();
        f.story = &long;
        let text = page(&f, false).description;
        assert_eq!(text.chars().count(), DESCRIPTION_MAX_JA);
        assert!(text.ends_with('…'));
        assert_eq!(shorten("a\n\n b", 10), "a b");
    }

    #[test]
    fn sitemap_lists_the_two_homepages() {
        let xml = sitemap_xml("https://shop.example");
        assert_eq!(xml.matches("<loc>").count(), 2);
        assert!(xml.contains("<loc>https://shop.example/?lang=en</loc>"));
    }
}
