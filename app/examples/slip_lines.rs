//! Prints, as hex, the raster rows a kitchen slip carries for
//! drawn lines, so a suite can look for a dish in a captured
//! slip: `slip_lines dish|note "line" ["line" …]`, or the item
//! row of a receipt: `slip_lines item COLUMNS NAME QUANTITY
//! AMOUNT`. Not part of the server.

use app::slip_text::{SlipFace, item_raster, slip_raster};

fn main() {
    let mut args = std::env::args().skip(1);
    let kind = args.next();
    let lines: Vec<String> = args.collect();
    let raster = match (kind.as_deref(), lines.as_slice()) {
        (Some("dish"), lines) => slip_raster(SlipFace::Dish, lines),
        (Some("note"), lines) => slip_raster(SlipFace::Note, lines),
        (Some("item"), [columns, name, quantity, amount]) => {
            let columns = columns.parse().expect("the paper's columns");
            item_raster(name, quantity, amount, columns)
        }
        _ => panic!("usage: slip_lines dish|note LINE... | item COLUMNS NAME QUANTITY AMOUNT"),
    }
    .expect("the slip font loads");
    let mut bytes = raster.bytes_per_row.to_le_bytes().to_vec();
    bytes.extend(raster.height_dots.to_le_bytes());
    // StarPRNT puts one byte between the size and the rows, so
    // only the rows are common to both printer families.
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    println!("{} {}", hex(&bytes), hex(&raster.data));
}
