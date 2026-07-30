use anyhow::{Context, Result};
use clap::Parser;
use rocksdb::{DB, Options};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[clap(author, version, about, long_about = None)]
struct Args {
    /// Path to the first database
    #[clap(short, long, value_parser)]
    db1: PathBuf,

    /// Path to the second database
    #[clap(short, long, value_parser)]
    db2: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let db1 = DB::open_for_read_only(&Options::default(), &args.db1, false)
        .with_context(|| format!("Failed to open db1 at {:?}", args.db1))?;

    let db2 = DB::open_for_read_only(&Options::default(), &args.db2, false)
        .with_context(|| format!("Failed to open db2 at {:?}", args.db2))?;

    println!("Successfully opened both databases.");
    println!("Comparing databases...");

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{:02x}", x)).collect()
    }

    let mut it1 = db1.raw_iterator();
    let mut it2 = db2.raw_iterator();
    it1.seek_to_first();
    it2.seek_to_first();
    let (mut scanned, mut diffs) = (0u64, 0u64);
    const PRINT_LIMIT: u64 = 50;
    while it1.valid() || it2.valid() {
        if it1.valid() && it2.valid() {
            let (k1, v1) = (it1.key().unwrap(), it1.value().unwrap());
            let (k2, v2) = (it2.key().unwrap(), it2.value().unwrap());
            match k1.cmp(k2) {
                std::cmp::Ordering::Equal => {
                    if v1 != v2 {
                        diffs += 1;
                        if diffs <= PRINT_LIMIT {
                            println!("VALUE DIFF key={} v1_len={} v2_len={}", hex(k1), v1.len(), v2.len());
                        }
                    }
                    it1.next();
                    it2.next();
                }
                std::cmp::Ordering::Less => {
                    diffs += 1;
                    if diffs <= PRINT_LIMIT {
                        println!("ONLY IN DB1 key={}", hex(k1));
                    }
                    it1.next();
                }
                std::cmp::Ordering::Greater => {
                    diffs += 1;
                    if diffs <= PRINT_LIMIT {
                        println!("ONLY IN DB2 key={}", hex(k2));
                    }
                    it2.next();
                }
            }
        } else if it1.valid() {
            diffs += 1;
            if diffs <= PRINT_LIMIT {
                println!("ONLY IN DB1 key={}", hex(it1.key().unwrap()));
            }
            it1.next();
        } else {
            diffs += 1;
            if diffs <= PRINT_LIMIT {
                println!("ONLY IN DB2 key={}", hex(it2.key().unwrap()));
            }
            it2.next();
        }
        scanned += 1;
        if scanned % 100_000_000 == 0 {
            println!("... {}M entries scanned, {} differences so far", scanned / 1_000_000, diffs);
        }
    }
    println!("DONE: {} entries scanned, {} differences.", scanned, diffs);
    if diffs > 0 {
        std::process::exit(2);
    }

    Ok(())
}