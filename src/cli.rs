/*
cli.rs contains cli logic using clap crate
*/

use crate::blueprint::{Created, apply_plan, build_plan, parse_source};
use crate::config::blueprints_dir;
use crate::scripts::run_scripts;
use crate::snapshot::Snapshot;
use crate::validate::validate_component;
use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

// ASCII banner printed above the top-level `--help` output. Kept as a separate
// `before_help` string so subcommand help stays short. Trailing whitespace is
// trimmed; without the `wrap_help` feature clap does not reflow these lines.
// The first line stays on the opening quote line: a `\` line continuation
// would strip the leading indentation of the next line.
const BANNER: &str = "           :!  .:
           7! ^YY.                .........                   ..       .
          .^ !?~:                J&##&&&&&&!                 7&#Y    7GB:
             .                   Y@@@P55PPJ.:!7:  ~!77777^ !!5@@@?7^!@@@:     !77~ ~77~ ^77!  ~77:
   ...               .:~!~       J@@&7!!:  :&@@~.G@@@@@@@J.@@@@@@@@P7@@&:     B@@5 P@@B :G@@5G@@5.
  .~?5!              ~~...       J@@@@@@7  ~@@@~^@@@J!&@@J ~~5@@&7~:7@@&:     B@@5 P@@G   Y@@@@?
   ^~~7!             .?5?~       J@@&!~!:  ^@@@~^@@@!.&@@J   ?@@&.  7@@@^ ... B@@5 P@@G   !@@@&^
   :^^:.               ^^:       Y@@&.     ~@@@~:&@@&&@@@J   ?@@@:  ?@@@&&&&&^5@@@&@@@Y  J@@#&@@!
                                 7PP5.     :PPP^ ^YPPPPPP!   !PP5.  ~PPPPPPPP: !5PPPY!  ~PP5:^PPP^
            .^7!.~
            J5! ?!
            ^^  :.";

// the CLI struct inherits from clap::Parser, which provides the command line parsing functionality
#[derive(Parser)]
#[command(
    name = "fiatlux",
    version,
    about = "Customizable project bootstrapper by D3nzus",
    before_help = BANNER
)]
pub struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// <blueprint> <project_name> - initializes project based on blueprint
    Init {
        blueprint: String,
        project_name: String,
        /// Print the plan without creating files or running scripts
        #[arg(long)]
        dry_run: bool,
        /// Scaffold into an existing project directory; existing files are skipped
        #[arg(long)]
        force: bool,
        /// Keep the partially generated project when writing or a script fails
        #[arg(long)]
        keep_on_error: bool,
    },
    /// - lists usable blueprints
    List,
    /// <blueprint_name> <path> - imports a blueprint
    Import {
        blueprint_name: String,
        source: PathBuf,
    },
}

pub fn match_command() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init {
            blueprint,
            project_name,
            dry_run,
            force,
            keep_on_error,
        } => {
            validate_component(&project_name, "project name")?;
            validate_component(&blueprint, "blueprint name")?;

            let dir = blueprints_dir()?;
            let blueprint_path = dir.join(format!("{blueprint}.yaml"));
            let source = std::fs::read_to_string(&blueprint_path).with_context(|| {
                format!(
                    "could not read blueprint `{blueprint}` at `{}`",
                    blueprint_path.display()
                )
            })?;

            // parse blueprint
            let blueprint_def = parse_source(&source).with_context(|| {
                format!("could not parse blueprint `{}`", blueprint_path.display())
            })?;

            // Build the plan before the dry-run branch so semantic problems
            // (invalid names, duplicate paths, conflicts) fail in a dry run too.
            let plan = build_plan(&blueprint_def.directories)
                .with_context(|| format!("invalid blueprint `{}`", blueprint_path.display()))?;

            let destination = std::env::current_dir()
                .context("could not determine the current working directory")?
                .join(&project_name);

            if dry_run {
                println!(
                    "Would scaffold '{project_name}' with '{blueprint}' at {}",
                    destination.display()
                );
                println!(
                    "  {} directories, {} files, {} scripts",
                    plan.dirs.len(),
                    plan.files.len(),
                    blueprint_def.scripts.len()
                );
                return Ok(());
            }

            let destination_exists = match std::fs::symlink_metadata(&destination) {
                Ok(meta) if !meta.is_dir() => bail!(
                    "destination `{}` exists and is not a directory",
                    destination.display()
                ),
                Ok(_) => true,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => false,
                Err(err) => {
                    return Err(err)
                        .with_context(|| format!("could not inspect `{}`", destination.display()));
                }
            };

            if destination_exists && !force {
                bail!(
                    "project directory `{}` already exists; pass `--force` to scaffold into it",
                    destination.display()
                );
            }

            // A forced run with scripts can modify pre-existing files and
            // create untracked output, so snapshot the directory before
            // touching it. A failed run restores this snapshot verbatim.
            let mut snapshot =
                if destination_exists && !keep_on_error && !blueprint_def.scripts.is_empty() {
                    Some(Snapshot::capture(&destination).with_context(|| {
                        format!(
                            "could not back up existing project directory `{}`",
                            destination.display()
                        )
                    })?)
                } else {
                    None
                };

            if destination_exists {
                println!(
                    "Reusing existing project directory `{}`",
                    destination.display()
                );
            } else {
                std::fs::create_dir(&destination).with_context(|| {
                    format!(
                        "could not create project directory `{}`",
                        destination.display()
                    )
                })?;
                println!("Created project directory `{}`", destination.display());
            }

            let mut created = Created::default();
            let outcome = apply_plan(&plan, &destination, force, &mut created)
                .with_context(|| {
                    format!("could not generate project in `{}`", destination.display())
                })
                .and_then(|()| {
                    println!("Generated project files in `{}`", destination.display());

                    run_scripts(&blueprint_def.scripts, &destination).with_context(|| {
                        format!(
                            "could not run blueprint scripts in `{}`",
                            destination.display()
                        )
                    })
                });

            if let Err(err) = outcome {
                if keep_on_error {
                    eprintln!(
                        "Kept partial project at `{}` (--keep-on-error)",
                        destination.display()
                    );
                } else if let Some(snapshot) = snapshot.take() {
                    match snapshot.restore() {
                        Ok(()) => eprintln!(
                            "warning: left pre-existing directory `{}` in place; \
                             restored its previous contents",
                            destination.display()
                        ),
                        Err(restore) => eprintln!(
                            "warning: could not restore pre-existing directory `{}`: {restore:#}",
                            destination.display()
                        ),
                    }
                } else if destination_exists {
                    // Only remove what this run created; pre-existing content
                    // stays in place.
                    created.rollback();
                    eprintln!(
                        "warning: left pre-existing directory `{}` in place",
                        destination.display()
                    );
                } else {
                    match std::fs::remove_dir_all(&destination) {
                        Ok(()) => {
                            eprintln!("Removed partial project at `{}`", destination.display())
                        }
                        Err(cleanup) => eprintln!(
                            "warning: could not remove `{}`: {cleanup}",
                            destination.display()
                        ),
                    }
                }

                return Err(err);
            }

            let discard = snapshot.take().map(Snapshot::discard);
            if let Some(Err(err)) = discard {
                eprintln!("warning: {err:#}");
            }

            println!("Successfully ran blueprint scripts");

            println!("Scaffolded '{project_name}' at {}", destination.display());
        }
        Commands::List => {
            let dir = blueprints_dir()?;

            // read all files in the blueprints directory, filter for .yaml files, and collect their names
            let mut names: Vec<String> = std::fs::read_dir(&dir)
                .with_context(|| format!("could not read `{}`", dir.display()))?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("yaml"))
                .filter_map(|path| path.file_stem().map(|s| s.to_string_lossy().into_owned()))
                .collect();

            names.sort();

            if names.is_empty() {
                println!(
                    "No blueprints imported yet. Use `fiatlux import <name> <path>` to add one."
                );
            } else {
                println!("Available blueprints:");
                for name in names {
                    println!("  - {name}");
                }
            }
        }
        Commands::Import {
            blueprint_name,
            source,
        } => {
            validate_component(&blueprint_name, "blueprint name")?;

            let dir = blueprints_dir()?;
            let dest = dir.join(format!("{blueprint_name}.yaml"));

            std::fs::copy(&source, &dest).with_context(|| {
                format!(
                    "could not copy `{}` to `{}`",
                    source.display(),
                    dest.display()
                )
            })?;

            println!(
                "Imported blueprint '{blueprint_name}' -> {}",
                dest.display()
            );
        }
    }

    Ok(())
}
