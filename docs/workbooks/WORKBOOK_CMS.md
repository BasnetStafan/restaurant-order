# Workbook — CMS: shop profile, notices, content pages (T1 Stage 2)

Suite: `scripts/test_cms.sh`. Design sources: Phase B
rulings (reference audit §14 as built): the shop profile
lives in the database and overrides the config fallback;
notices publish/unpublish and appear on BOTH customer
menus; content pages are staff-managed plain-text pages
served at /info/{slug} and linked from the customer chrome;
bodies are plain text, never HTML; an unpublished page or
notice is invisible to customers. The suite follows the EC
CMS suite's discipline for the shared profile row: snapshot
it first, restore it through the same form at the end.

| ID | Scenario | Expected result |
|---|---|---|
| C-01 | Open a customer page while a shop profile row exists | The shop name shown is the DATABASE profile's name, not the config file's fallback |
| C-02 | Save the shop profile with a new name, phone, address and hours through the staff form | The stored profile changes and customer pages show the new name on the next request |
| C-03 | Create a notice and publish it | The notice appears on the dine-in menu AND on the takeout menu |
| C-04 | Read the published notice in EN mode (language toggle) | The notice's English title/body are shown |
| C-05 | Unpublish the notice (edit with publish off) | The notice disappears from both menus |
| C-06 | Create a notice and leave it unpublished | It never appears on either menu |
| C-07 | Create a content page (slug, title, body) and publish it | GET /info/{slug} answers 200 with the title and body |
| C-08 | The page body contains HTML markup typed as text | The body renders as plain text: the markup is escaped in the served page, not interpreted |
| C-09 | While the page is published, open the customer landing page | The page is linked from the customer chrome (an /info/{slug} link is present) |
| C-10 | Unpublish the content page | GET /info/{slug} no longer serves it to customers (404) |
| C-11 | Edit the page's body and republish | /info/{slug} shows the edited body |
| C-12 | Delete the content page | /info/{slug} is 404 and the row is gone |
| C-13 | Delete the notice | It is gone from the staff list and from both menus |
| C-14 | A signed-out visitor tries to POST to a CMS admin endpoint | Not accepted (no change is made) |
| C-15 | Staff create/edit/delete CMS content | Audit rows are written for the content actions naming the acting staff member (the app's append-only audit design) |
| C-16 | Two published notices with different display_order values | They render on the menus in display_order order |
| C-17 | Save the shop profile with an invoice registration number (登録番号) typed into the profile form's new field (RP-14) | The value is stored on the single profile row and shown again on the form; it rides the profile's existing form-ticket guard. A non-blank value that is not T followed by 13 digits is refused with a field error and nothing is stored; leaving the field blank stores blank (the receipt then prints no registration line) |
| C-18 | A guest opens an information page (C-08) | The page's back link follows the front the guest is actually using: a phone holding a table binding returns to the dine-in menu (/menu); any other visitor returns to the takeout menu (/takeout) |
| MANUAL-1 | The config fallback with NO profile row in the database | Design: the config shop_name is the fallback when no row exists. Not suite-tested: proving it needs the shared profile row deleted, and suites never delete Basnet's data. Provenance: Phase B build notes; verify by eye on a scratch install if ever needed |
