//! `cargo run --release -p runner -- [worlds] [years] [file.csv]`

use runner::{CSV_HEADER, play_all, report};

fn main() {
    let mut args = std::env::args().skip(1);
    let worlds = args.next().map_or(100, |a| a.parse().expect("number of worlds"));
    let years = args.next().map_or(600, |a| a.parse().expect("number of years"));
    let results = play_all(worlds, years);
    println!("{}", report(&results, years));
    if let Some(file) = args.next() {
        let rows: String = results.iter().flatten().map(|outcome| outcome.csv.as_str()).collect();
        std::fs::write(&file, format!("{CSV_HEADER}{rows}")).expect("could not write the CSV file");
        println!("Wrote {file}");
    }
}
