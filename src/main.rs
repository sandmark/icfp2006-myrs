use std::{
    char,
    error::Error,
    fs,
    io::{self, stdout, Read, Write},
};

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
    freelist: Vec<usize>,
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
            freelist: vec![],
        })
    }

    fn spin(&mut self) {
        loop {
            let platter = self.programs[0][self.finger as usize];
            let op = platter >> 28;
            let c = (platter & ((1 << 3) - 1)) as usize;
            let b = ((platter >> 3) & ((1 << 3) - 1)) as usize;
            let a = ((platter >> 6) & ((1 << 3) - 1)) as usize;

            match op {
                0 => {
                    // Conditional Move
                    if self.registers[c] != 0 {
                        self.registers[a] = self.registers[b];
                    }
                }
                1 => {
                    // Array Index
                    self.registers[a] =
                        self.programs[self.registers[b] as usize][self.registers[c] as usize];
                }
                2 => {
                    // Array Amendment
                    self.programs[self.registers[a] as usize][self.registers[b] as usize] =
                        self.registers[c];
                }
                3 => {
                    // Addition
                    self.registers[a] = self.registers[b].wrapping_add(self.registers[c]);
                }
                4 => {
                    // Multiplication
                    self.registers[a] = self.registers[b].wrapping_mul(self.registers[c]);
                }
                5 => {
                    // Division
                    self.registers[a] = self.registers[b] / self.registers[c];
                }
                6 => {
                    // Not-And
                    self.registers[a] = !(self.registers[b] & self.registers[c]);
                }
                7 => {
                    // Halt
                    break;
                }
                8 => {
                    // Allocation
                    let platters: Vec<u32> = vec![0; self.registers[c] as usize];
                    let ptr = match self.freelist.pop() {
                        Some(n) => {
                            // Re-allocate
                            self.programs[n] = platters;
                            n
                        }
                        None => {
                            // Allocate
                            let n = self.programs.len();
                            self.programs.push(platters);
                            n
                        }
                    };

                    self.registers[b] = ptr as u32;
                }
                9 => {
                    // Abandonment
                    self.freelist.push(self.registers[c] as usize);
                }
                10 => {
                    // Output
                    let Some(ch) = char::from_u32(self.registers[c]) else {
                        eprintln!("有効な文字コードではありません: {}", self.registers[c]);
                        break;
                    };
                    print!("{}", ch);
                    stdout().flush().unwrap();
                }
                11 => {
                    // Input
                    let mut buf = [0_u8];
                    io::stdin().read_exact(&mut buf).unwrap();
                    self.registers[c] = buf[0] as u32;
                }
                12 => {
                    // Load Program
                    if self.registers[b] != 0 {
                        // Copy
                        self.programs[0] = self.programs[self.registers[b] as usize].clone();
                    }
                    self.finger = self.registers[c];
                    continue;
                }
                13 => {
                    // Orthography
                    let value = platter & ((1 << 25) - 1); // 右側25ビットの値
                    let a = (platter << 4) >> 29; // 26, 27, 28ビットの値
                    self.registers[a as usize] = value;
                }
                _ => unreachable!(),
            }

            self.finger += 1;
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    if args.verbose {
        println!("DEBUG {args:?}");
    }

    let mut um = UM::new(&args.path.expect("path must be specified."))?;
    um.spin();

    Ok(())
}
