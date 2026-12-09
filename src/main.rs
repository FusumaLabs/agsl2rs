//! The `agsl2rs` command line.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use agsl2rs::compose::Corpus;
use agsl2rs::spec::Spec;
use agsl2rs::{Error, Result, themes, tracks};
use clap::{Parser, Subcommand};

/// Translate AGSL shaders to Rust, and generate the legendary-theme effects of pixshade.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Generate every `th_*.rs` of the legendary themes into a pixshade checkout.
    Themes {
        /// The app's AGSL directory (`.../resources/agsl`).
        #[arg(long, env = "AGSL_ROOT")]
        agsl: PathBuf,
        /// The pixshade checkout to write into.
        #[arg(long, env = "PIXSHADE_DIR")]
        pixshade: PathBuf,
        /// The spec.
        #[arg(long, default_value = "themes.toml")]
        spec: PathBuf,
    },
    /// Translate AGSL files (one program) to a Rust module, on stdout or into a file.
    Translate {
        /// The AGSL files, concatenated in order (helpers first, the one with `main` last).
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// The Rust module name.
        #[arg(long, short, default_value = "shader")]
        module: String,
        /// Write here instead of stdout.
        #[arg(long, short)]
        out: Option<PathBuf>,
    },
    /// Write the Mission S circuits (`th_missions_tracks.rs`) from the app's Kotlin track data.
    Tracks {
        /// `MissionSTrackData.kt`.
        #[arg(long, env = "MISSION_TRACKS_KT")]
        kotlin: PathBuf,
        /// Where to write.
        #[arg(long)]
        out: PathBuf,
    },
    /// Show which helper files each AGSL `main` needs, and fail if one does not translate.
    Check {
        /// The app's AGSL directory.
        #[arg(long, env = "AGSL_ROOT")]
        agsl: PathBuf,
        /// The spec.
        #[arg(long, default_value = "themes.toml")]
        spec: PathBuf,
        /// Only this main (path relative to the AGSL directory).
        main: Option<String>,
    },
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Cmd::Themes {
            agsl,
            pixshade,
            spec,
        } => {
            let spec = Spec::parse(&fs::read_to_string(spec)?)?;
            let corpus = Corpus::load(&agsl, &spec)?;
            for note in themes::emit_all(&corpus, &pixshade)? {
                println!("{note}");
            }
            Ok(())
        }
        Cmd::Translate { files, module, out } => {
            let mut read = Vec::new();
            for f in &files {
                read.push((f.display().to_string(), fs::read_to_string(f)?));
            }
            let rust = agsl2rs::standalone::translate(&read, &module)?;
            match out {
                Some(path) => fs::write(path, rust)?,
                None => print!("{rust}"),
            }
            Ok(())
        }
        Cmd::Tracks { kotlin, out } => {
            fs::write(out, tracks::render(&fs::read_to_string(kotlin)?)?)?;
            Ok(())
        }
        Cmd::Check { agsl, spec, main } => {
            let spec = Spec::parse(&fs::read_to_string(spec)?)?;
            let corpus = Corpus::load(&agsl, &spec)?;
            let mains = main.map_or_else(|| corpus.mains.clone(), |m| vec![m]);
            let mut bad = 0;
            for m in &mains {
                match corpus.compose(m) {
                    Ok(files) => {
                        let helpers: Vec<&str> = files
                            .iter()
                            .filter(|f| *f != m)
                            .map(String::as_str)
                            .collect();
                        println!("ok    {m}  {helpers:?}");
                    }
                    Err(e) => {
                        bad += 1;
                        println!("FAIL  {m}  {e}");
                    }
                }
            }
            println!("{} of {} translate", mains.len() - bad, mains.len());
            if bad > 0 {
                Err(Error::new(format!("{bad} programs do not translate")))
            } else {
                Ok(())
            }
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("agsl2rs: {e}");
            ExitCode::FAILURE
        }
    }
}
