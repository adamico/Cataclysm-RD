//! Fields-only soak run, Rust side.
//!
//! `cargo run --release -p fields-harness --bin soak -- <layout> <definitions-case> <seeds-file> <turns> <out-dir> [--dump-every]`
//!
//! Same layout and run conventions as the recorder, but the dice are live:
//! [`dice::BaselineDice`] over `SplitMix64` seeded from the soak seed, not a
//! replay and not BN's stream. Writes `<out-dir>/seed-<s>.dump.jsonl` in
//! `bn-fields-dump/1`, so `soak/summarise_dumps.py` and `soak/compare_soak.py`
//! read both sides the same way. `<definitions-case>` is any recorded case of
//! the same layout: the terrain, furniture and item definitions come from BN
//! through it.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fields::FieldTypes;
use fields_harness::case::Case;
use fields_harness::dump::snapshot;
use fields_harness::layout::Layout;
use fields_harness::world::World;

const USAGE: &str =
    "usage: soak <layout> <definitions-case> <seeds-file> <turns> <out-dir> [--dump-every]";

struct Arguments {
    layout: PathBuf,
    definitions: PathBuf,
    seeds: PathBuf,
    turns: i32,
    out: PathBuf,
    dump_every: bool,
}

impl Arguments {
    fn parse(args: &[String]) -> Option<Self> {
        let [layout, definitions, seeds, turns, out, rest @ ..] = args else {
            return None;
        };
        Some(Self {
            layout: layout.into(),
            definitions: definitions.into(),
            seeds: seeds.into(),
            turns: turns.parse().ok()?,
            out: out.into(),
            dump_every: rest.iter().any(|flag| flag == "--dump-every"),
        })
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(arguments) = Arguments::parse(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    match run(&arguments) {
        Ok(()) => {
            println!(
                "rust soak: {} turns -> {}",
                arguments.turns,
                arguments.out.display()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("soak: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &Arguments) -> Result<(), Box<dyn std::error::Error>> {
    let content = fields_harness::content_dir().ok_or("no BN Content: set RD_CONTENT_DIR")?;
    let types = FieldTypes::load_bn(&content)?;
    let layout = Layout::load(&arguments.layout)?;
    let definitions = Case::load(&arguments.definitions)?;
    let seeds = std::fs::read_to_string(&arguments.seeds)?
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| line.trim().parse::<u64>())
        .collect::<Result<Vec<_>, _>>()?;
    std::fs::create_dir_all(&arguments.out)?;
    for seed in seeds {
        write_run(
            &types,
            &layout,
            &definitions,
            seed,
            arguments,
            &arguments.out,
        )?;
    }
    Ok(())
}

fn write_run(
    types: &FieldTypes,
    layout: &Layout,
    definitions: &Case,
    seed: u64,
    arguments: &Arguments,
    out: &Path,
) -> std::io::Result<()> {
    let mut world = World::new(
        types,
        layout,
        &definitions.terrain_definitions,
        &definitions.furniture_definitions,
        &definitions.item_definitions,
    );
    let mut dice = fields_harness::soak_dice(seed);
    let mut text = snapshot(&world, seed, 0);
    for turn in 1..=arguments.turns {
        world.run_turn(&mut dice);
        if turn == arguments.turns || arguments.dump_every {
            text += &snapshot(&world, seed, turn);
        }
    }
    std::fs::write(out.join(format!("seed-{seed}.dump.jsonl")), text)
}
