use std::{
    char, fs,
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
            // FIXME: use anyhow
            programs: vec![program.unwrap()],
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
                    // FIXME: ゼロ除算で panic する。 anyhow::bail! すべき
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
                    // FIXME: ID 0 と double free のチェックがない
                    // FIXME: programs[id] のメモリが解放されていない -> Vec::new() で置換すべき
                    self.freelist.push(self.registers[c] as usize);
                }
                10 => {
                    // Output
                    // FIXME: char::from_u32(200) のとき U+00C8 となり
                    // UTF-8 2バイト列 (0xC3, 0x88) を出力してしまう。
                    // stdout().write_all(&[byte]) で書くべき。
                    let ch = char::from_u32(self.registers[c]).with_context(|| {
                        format!("Op 10(Output): char from u32 {}", self.registers[c])
                    })?;
                    print!("{}", ch);

                    // FIXME: バイトごとに flush は極端に遅い
                    // BufWriter<Stdout> を UM に持たせれば 10~100 倍高速化
                    stdout().flush().context("Op 10(Output): flushing stdout")?;
                }
                11 => {
                    // Input
                    let mut buf = [0_u8];

                    // FIXME: EOF で panic する
                    // 仕様: EOF のときはレジスタ C を 0xFFFFFFFF にする
                    // read を使って Ok(0) を EOF として処理する
                    io::stdin().read_exact(&mut buf).unwrap();
                    self.registers[c] = buf[0] as u32;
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

                    // FIXME: (platter >> 25) & 0b111 のほうが直感的
                    let a = (platter << 4) >> 29; // 26, 27, 28ビットの値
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
