//! Prints, as hex, the raster rows a kitchen slip carries for
//! drawn lines, so a suite can look for a dish in a captured
//! slip: `slip_lines dish|note "line" ["line" …]`. Not part of
//! the server.

use app::slip_text::{SlipFace, slip_raster};

fn main() {
    let mut args = std::env::args().skip(1);
    let face = match args.next().as_deref() {
        Some("dish") => SlipFace::Dish,
        Some("note") => SlipFace::Note,
        _ => panic!("usage: slip_lines dish|note LINE..."),
    };
    let lines: Vec<String> = args.collect();
    let raster = slip_raster(face, &lines).expect("the slip font loads");
    let mut bytes = raster.bytes_per_row.to_le_bytes().to_vec();
    bytes.extend(raster.height_dots.to_le_bytes());
    // StarPRNT puts one byte between the size and the rows, so
    // only the rows are common to both printer families.
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    println!("{} {}", hex(&bytes), hex(&raster.data));
}
