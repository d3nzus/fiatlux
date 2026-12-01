use anyhow::{Context, bail};
use std::path::Path;

// runs a single command in the working directory
fn run_shell(cmd_str: &str, cwd: &Path) -> anyhow::Result<std::process::ExitStatus> {
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("cmd")
        .args(["/C", cmd_str])
        .current_dir(cwd)
        .status()
        .with_context(|| format!("failed to run `{cmd_str}`"))?;

    #[cfg(not(target_os = "windows"))]
    let status = std::process::Command::new("sh")
        .args(["-c", cmd_str])
        .current_dir(cwd)
        .status()
        .with_context(|| format!("failed to run `{cmd_str}`"))?;

    Ok(status)
}

// runs blueprint scripts in order from the generated project directory
pub fn run_scripts(scripts: &[String], cwd: &Path) -> anyhow::Result<()> {
    for script in scripts {
        let status = run_shell(script, cwd)
            .with_context(|| format!("failed to execute blueprint script `{script}`"))?;

        if !status.success() {
            bail!("blueprint script `{script}` exited with status {status}");
        }
    }

    Ok(())
}
