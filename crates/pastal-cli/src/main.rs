//! Headless entry point for runs and benchmarks.

mod instance;

use std::{
    collections::HashMap,
    error::Error,
    fs,
    process::ExitCode,
    sync::{OnceLock, atomic::AtomicBool},
    thread,
    time::{Duration, Instant},
};

use pastal_solver::{Budget, ENGINE_VERSION, Options, solve};

const USAGE: &str = "\
usage: pastal-cli --version
       pastal-cli nest <instance.json> [options]

options:
  --moves <n>     moves per restart; the result can be reproduced (default 20000)
  --seconds <n>   stop after this time instead; cannot be reproduced
  --restarts <n>  independent searches (default: one per processor thread)
  --seed <n>      start of the random numbers (default 1)
  --svg <file>    draw the marker";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["--version"] => {
            println!("pastal-cli {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["nest", path, options @ ..] => nest(path, options),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

const OPTIONS: [&str; 5] = ["--moves", "--seconds", "--restarts", "--seed", "--svg"];

fn nest(path: &str, args: &[&str]) -> Result<(), Box<dyn Error>> {
    let mut given = HashMap::new();
    for pair in args.chunks(2) {
        match pair {
            [name, value] if OPTIONS.contains(name) => given.insert(*name, *value),
            _ => return Err(format!("unknown or incomplete option\n{USAGE}").into()),
        };
    }
    let number = |name: &str| given.get(name).map(|v| v.parse::<u64>()).transpose();
    let budget = match number("--seconds")? {
        Some(seconds) => Budget::Time(Duration::from_secs(seconds)),
        None => Budget::Moves(number("--moves")?.unwrap_or(20_000)),
    };
    let restarts = match number("--restarts")? {
        Some(n) => n.try_into()?,
        None => thread::available_parallelism()?.get().try_into()?,
    };
    let options = Options {
        seed: number("--seed")?.unwrap_or(1),
        restarts,
        budget,
    };

    let loaded = instance::load(&fs::read_to_string(path)?)?;
    let start = Instant::now();
    let first = OnceLock::new();
    let marker = solve(&loaded.spec, options, &AtomicBool::new(false), &|_| {
        first.get_or_init(|| start.elapsed());
    })?;
    println!(
        "{}\tlength {:.3}\tefficiency {:.3} %\t{:.1} s\tfirst marker {:.2} s\tseed {}\tengine {ENGINE_VERSION}",
        loaded.name,
        marker.marker().length.to_mm() * loaded.scale,
        marker.efficiency() * 100.0,
        start.elapsed().as_secs_f64(),
        first.get().unwrap_or(&Duration::ZERO).as_secs_f64(),
        options.seed,
    );
    if let Some(file) = given.get("--svg") {
        fs::write(file, pastal_io::svg::draw(&loaded.spec, &marker))?;
    }
    Ok(())
}
