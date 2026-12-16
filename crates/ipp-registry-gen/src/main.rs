use clap::Parser;

#[derive(Parser, Debug, Clone)]
struct Args {}

fn main() {
  let args = Args::parse();
}
