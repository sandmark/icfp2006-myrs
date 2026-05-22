use std::{error::Error, fs};

use clap::Parser;

#[derive(Parser, Debug)]
#[clap(author = "sandmark", version, about)]
/// Application configuration
struct Args {
    /// whether to be verbose
    #[arg(short = 'v')]
    verbose: bool,

    /// path to UMIX VM
    #[arg()]
    path: Option<String>,
}

/// UMIX VM
struct UM {
    registers: [u32; 8],
    programs: Vec<Vec<u32>>,
    finger: u32,
}

impl UM {
    fn new(path: &str) -> Result<Self, Box<dyn Error>> {
        let bytes = fs::read(path)?;
        let program: Result<Vec<u32>, Box<dyn Error>> = bytes
            .chunks_exact(4)
            .map(|chunk| {
                let array = chunk.try_into()?;
                Ok(u32::from_be_bytes(array))
            })
            .collect();

        Ok(Self {
            registers: [0, 0, 0, 0, 0, 0, 0, 0],
            programs: vec![program.unwrap()],
            finger: 0,
        })
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    if args.verbose {
        println!("DEBUG {args:?}");
    }

    let mut um = UM::new(&args.path.expect("path must be specified."))?;

    Ok(())
}
