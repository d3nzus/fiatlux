/*
cli.rs contains cli logic using clap crate
*/

use crate::blueprint::{apply_plan, build_plan, parse_source};
use crate::config::blueprints_dir;
use crate::scripts::run_scripts;
use crate::validate::validate_component;
use anyhow::Context;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

// the CLI struct inherits from clap::Parser, which provides the command line parsing functionality
#[derive(Parser)]
#[command(
    name = "fiatlux",
    version,
    about = "Customizable project bootstrapper by D3nzus"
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
        #[arg(long)]
        dry_run: bool,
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

            std::fs::create_dir(&destination).with_context(|| {
                format!(
                    "could not create project directory `{}`",
                    destination.display()
                )
            })?;
            println!("Created project directory `{}`", destination.display());

            apply_plan(&plan, &destination).with_context(|| {
                format!("could not generate project in `{}`", destination.display())
            })?;
            println!("Generated project files in `{}`", destination.display());

            run_scripts(&blueprint_def.scripts, &destination).with_context(|| {
                format!(
                    "could not run blueprint scripts in `{}`",
                    destination.display()
                )
            })?;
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
