use std::{
    fs,
    io::{self, stdout, Read, Write},
};

use anyhow::{Context, Result};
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
    path: String,
}

/// UMIX VM
struct UM {
    registers: [u32; 8],
    programs: Vec<Vec<u32>>,
    finger: u32,
    freelist: Vec<usize>,
}

impl UM {
    fn new(path: &str) -> Result<Self> {
        let bytes = fs::read(path).with_context(|| format!("reading bytes from file `{path}`"))?;
        let program: Result<Vec<u32>> = bytes
            .chunks_exact(4)
            .map(|chunk| {
                let array = chunk
                    .try_into()
                    .with_context(|| format!("constructing u32 from {chunk:?}"))?;
                Ok(u32::from_be_bytes(array))
            })
            .collect();

        Ok(Self {
            registers: [0; 8],
            programs: vec![program.context("loading program")?],
            finger: 0,
            freelist: vec![],
        })
    }

    fn spin(&mut self) -> Result<()> {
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
                    if self.registers[c] == 0 {
                        anyhow::bail!("Op 5(Division): Divide by zero");
                    }
                    self.registers[a] = self.registers[b] / self.registers[c];
                }
                6 => {
                    // Not-And
                    self.registers[a] = !(self.registers[b] & self.registers[c]);
                }
                7 => {
                    // Halt
                    break Ok(());
                }
                8 => {
                    // Allocation
                    let size = self.registers[c] as usize;
                    let ptr = match self.freelist.pop() {
                        Some(n) => {
                            // NOTE: freelist ヒットでバッファを再利用
                            self.programs[n].resize(size, 0); // capacity が足りれば realloc しない
                            n
                        }
                        None => {
                            // Allocate
                            let n = self.programs.len();
                            self.programs.push(vec![0; size]);
                            n
                        }
                    };

                    self.registers[b] = ptr as u32;
                }
                9 => {
                    // Abandonment
                    // NOTE: VM 側で double free セーフなのでチェックしない
                    let id = self.registers[c] as usize;
                    if id == 0 {
                        anyhow::bail!("Op 9(Abandonment): cannot abandon array 0");
                    }

                    self.programs[id].clear();
                    self.freelist.push(self.registers[c] as usize);
                }
                10 => {
                    // Output
                    let byte = self.registers[c] as u8; // 上位ビット切り捨て
                    stdout().write_all(&[byte]).with_context(|| {
                        format!("Op 10(Output): writing `[{byte:?}]` to stdout")
                    })?;

                    // FIXME: バイトごとに flush は極端に遅い
                    // BufWriter<Stdout> を UM に持たせれば 10~100 倍高速化
                    stdout().flush().context("Op 10(Output): flushing stdout")?;
                }
                11 => {
                    // Input
                    let mut buf = [0_u8];
                    let n = io::stdin()
                        .read(&mut buf)
                        .context("Op 11(Input): reading character")?;

                    self.registers[c] = if n == 0 {
                        u32::MAX // EOF
                    } else {
                        buf[0] as u32
                    };
                }
                12 => {
                    // Load Program
                    if self.registers[b] != 0 {
                        // Copy
                        // TODO: 最適化候補 -> Rc, CoW など
                        self.programs[0] = self.programs[self.registers[b] as usize].clone();
                    }
                    self.finger = self.registers[c];
                    continue;
                }
                13 => {
                    // Orthography
                    let value = platter & ((1 << 25) - 1); // 右側25ビットの値
                    let a = (platter >> 25) & 0b111; // 25, 26, 27ビットの値
                    self.registers[a as usize] = value;
                }
                _ => {
                    // malformed input で到達しうるため bail! すべき
                    unreachable!()
                }
            }

            self.finger += 1;
        }
    }
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.verbose {
        // UM 出力と混ざるため stderr にすべき
        println!("DEBUG {args:?}");
    }

    let mut um = UM::new(&args.path)?;
    um.spin()
}
