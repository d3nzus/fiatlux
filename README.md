<p align="center">
  <img width="100%" alt="FiatLux" src="docs/logo.png" />
</p>

<h1 align="center">FiatLux</h1>

<p align="center">
  <i>"Let there be light."</i>
</p>

<p align="center">
  Scaffold any project from a reusable YAML blueprint.
</p>

<p align="center">
  <a href="https://github.com/d3nzus/fiatlux/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/d3nzus/fiatlux/actions/workflows/ci.yml/badge.svg" /></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg" /></a>
</p>

**FiatLux** is a command-line tool for reproducing your preferred project setup on demand. Define a directory tree and setup commands once in a **blueprint**, then create the same starting point for every new project with a single command.

It is aimed at languages and frameworks that have no bootstrapper, or whose defaults you would rather replace.

## Features

- **Reusable blueprints** — describe nested directories and files in a small YAML schema.
- **One-command scaffolding** — `fiatlux init <blueprint> <project-name>` builds the tree for you.
- **Setup scripts** — run commands such as `npm install` or `cargo init` in order, from the project root.
- **Blueprint management** — import blueprints from files and list what is available.
- **Dry runs** — preview where a project would be created without touching the filesystem.
- **Cross-platform** — Windows, macOS, and Linux, with a short `fl` alias for `fiatlux`.

> [!WARNING]
> Blueprints can run arbitrary commands on your machine. Only initialize projects from blueprints you trust, and review the `scripts` section before running one. `--dry-run` never executes scripts.

## Quick start

FiatLux reads blueprints from a per-user config directory. Create a file named `hello.yaml` anywhere:

```yaml
directories:
  - src:
      - main.js
  - public:
      - index.html
  - README.md
  - .gitignore
scripts:
  - npm init -y
  - npm install express
```

Import it, check that it is listed, preview, then scaffold:

```bash
fiatlux import hello hello.yaml
fiatlux list
fiatlux init hello my-app --dry-run
fiatlux init hello my-app
```

From the parent directory of `my-app`:

```text
my-app/
├── src/
│   └── main.js
├── public/
│   └── index.html
├── README.md
└── .gitignore
```

Files are created empty; fill them in or let your scripts do it. The scripts run from inside `my-app`, so `npm init -y` applies to the new project.

## Installation

### Windows (prebuilt)

1. Download the latest `fiatlux.exe` and `fl.exe` from the [Releases page](https://github.com/d3nzus/fiatlux/releases).
2. Extract them to a permanent folder, for example `C:\Users\<you>\bin\`.
3. Add that folder to your `PATH`:
   - Press <kbd>Windows</kbd>, search for **"Environment Variables"**, and open **"Edit the system environment variables"**.
   - Click **Environment Variables**, then under **User variables** select **Path** and click **Edit**.
   - Choose **New**, paste the folder path, and confirm with **OK**.
4. Open a new terminal and verify:

   ```bash
   fiatlux --version
   fl --version
   ```

### macOS / Linux (from source)

FiatLux is a Rust crate. With a Rust toolchain installed:

```bash
git clone https://github.com/d3nzus/fiatlux
cd fiatlux
cargo install --path .
```

This installs both `fiatlux` and `fl` into `~/.cargo/bin`. Make sure that directory is on your `PATH`.

### Requirements

- **Prebuilt binaries:** no runtime dependencies.
- **Building from source:** Rust 1.85 or newer (the crate uses the 2024 edition).

## Usage

```text
fiatlux <command> [arguments]
fl      <command> [arguments]
```

| Command | Description |
|---|---|
| `fiatlux init <blueprint> <project-name>` | Create `<project-name>` in the current directory from an imported blueprint. |
| `fiatlux init <blueprint> <project-name> --dry-run` | Validate the blueprint and print the destination plus a plan summary, without creating files or running scripts. |
| `fiatlux init <blueprint> <project-name> --force` | Scaffold into an existing project directory. Existing files are skipped, never overwritten. |
| `fiatlux init <blueprint> <project-name> --keep-on-error` | Keep the partially generated project when writing or a script fails. |
| `fiatlux list` | List the blueprint names available locally. |
| `fiatlux import <name> <path>` | Copy a blueprint file into the local blueprint directory as `<name>.yaml`. |

Notes:

- `<project-name>` must be a single folder name. Path separators, `.`/`..`, trailing dots or spaces, the characters `<>:"|?*`, and Windows reserved device names such as `CON` or `COM1` are rejected.
- File and directory names inside a blueprint follow the same rules. Declaring the same path twice, as both a file and a directory, or with names that collide only by case is an error.
- `init` writes into the current working directory. Run it from the parent folder of the project you want to create.
- If writing files or running a script fails, `init` removes the directory it created. With `--force`, a run without scripts removes only the entries added by that run. When scripts run, the existing directory is snapshotted first and restored on failure, undoing script edits and removing script-created output; pre-existing content is left untouched.
- `import` copies the source file as-is and currently overwrites an existing blueprint with the same name without prompting.
- `list` shows blueprints with a lowercase `.yaml` extension.

## Blueprint format

A blueprint is a YAML file with the optional top-level keys `directories` and `scripts`. It may also declare `description`, `author`, and `version` metadata. Unknown top-level keys are rejected, and a blueprint that defines neither directories nor scripts is an error.

```yaml
directories:
  - src:
      - components:
          - Button.jsx
      - main.jsx
  - public:
      - index.html
  - README.md
  - .gitignore
scripts:
  - npm init -y
  - npm install react react-dom
```

### `directories`

`directories` is a nested list. A bare string is a file; a mapping is a directory whose value is another list of entries.

```yaml
directories:
  - src:
      - main.js       # src/main.js
      - utils:
          - helpers.js # src/utils/helpers.js
  - TODO              # TODO.txt (see below)
  - .gitignore        # .gitignore
```

File names containing a `.` are kept exactly as written, including dotfiles and names such as `v1.2` or `archive.tar.gz`. A file name without a `.` gets a `.txt` extension (`TODO` becomes `TODO.txt`). Files are always created empty. Every name is validated before the `.txt` fallback is applied.

### `scripts`

`scripts` is an ordered list of shell commands. They run from the generated project root using `cmd /C` on Windows and `sh -c` elsewhere. Execution stops at the first command that exits non-zero, and FiatLux reports which script failed.

```yaml
scripts:
  - npm init -y
  - npm install express
```

Unknown top-level keys, duplicate mapping keys, duplicate or conflicting paths, and empty blueprints are rejected before anything is written, so typos such as `directorie:` fail loudly instead of producing an empty project.

> [!NOTE]
> `docs/DSL.md` is being rewritten to describe this YAML format; until then, the schema above is authoritative.

## Where blueprints live

FiatLux resolves the OS config directory and stores blueprints in `fiatlux/blueprints` inside it. The directory is created automatically on first use.

| OS | Path |
|---|---|
| Windows | `%APPDATA%\fiatlux\blueprints` |
| Linux | `${XDG_CONFIG_HOME:-~/.config}/fiatlux/blueprints` |
| macOS | `~/Library/Application Support/fiatlux/blueprints` |

Set `FIATLUX_CONFIG_DIR` to override the FiatLux config directory, for example to keep blueprints in a sandbox or to isolate test runs:

```bash
FIATLUX_CONFIG_DIR=/tmp/fiatlux-config fiatlux list
```

Blueprints are then read from and written to `$FIATLUX_CONFIG_DIR/blueprints`. A relative value is resolved against the current directory. The variable takes precedence over the OS config directory; when it is set but empty, FiatLux exits with an error instead of falling back to your real config.

FiatLux does not use a `~/.fiatlux` directory and does not install blueprints automatically.

### Premade blueprints

The repository ships examples in [`premade_blueprints/`](premade_blueprints): `react-express.yaml` and `react-vite.yaml`. They are not read by the binary; import them manually from a clone:

```bash
fiatlux import react-express premade_blueprints/react-express.yaml
fiatlux import react-vite premade_blueprints/react-vite.yaml
```

`react-vite` delegates to the official [`create-vite`](https://github.com/vitejs/vite/tree/main/packages/create-vite) React template, so it produces a working Vite project with `dev`, `build`, `lint`, and `preview` scripts instead of a custom tree. It also installs the [`vite-react-best-practices`](https://github.com/claudiocebpaz/vite-react-best-practices) agent skill into `.agents/skills/` and writes `skills-lock.json`, pinned to commit `e53dd6f`. Refresh it later with `npx skills update` or check it with `npx skills check`.

It requires network access and a current Node.js LTS, and expects an npm-safe project name (lowercase letters, digits, and hyphens).

## Repository layout

```text
fiatlux/
├── .github/workflows/ci.yml   # formatting, lint, and test checks
├── docs/
│   ├── DSL.md                 # blueprint documentation (being updated)
│   └── logo.png
├── premade_blueprints/
│   ├── react-express.yaml     # example blueprints, imported manually
│   └── react-vite.yaml
├── src/
│   ├── bin/
│   │   └── fl.rs              # short alias for the fiatlux binary
│   ├── blueprint.rs           # schema parsing, plan building, file creation
│   ├── cli.rs                 # command definitions and dispatch
│   ├── config.rs              # blueprint config directory resolution
│   ├── lib.rs                 # crate entry point shared by both binaries
│   ├── main.rs                # fiatlux binary entry point
│   ├── scripts.rs             # blueprint script execution
│   ├── snapshot.rs            # forced-run backup and restore
│   └── validate.rs            # path component validation
├── tests/
│   ├── common/mod.rs          # isolated environment for CLI tests
│   ├── config_dir.rs          # FIATLUX_CONFIG_DIR integration tests
│   └── init.rs                # init validation, conflicts, and rollback tests
├── Cargo.toml
├── CONTRIBUTING.md
├── LICENSE
└── README.md
```

## Development

```bash
cargo build
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
```

Integration tests set `FIATLUX_CONFIG_DIR` to a temporary directory, so `cargo test` never reads or writes your real blueprints.

CI runs the formatting, lint, and test checks on Ubuntu for pushes and pull requests to `main`. See [CONTRIBUTING.md](CONTRIBUTING.md) for the contribution workflow.

## Roadmap

Planned improvements, in rough priority order:

- [x] Validate project names, file entries, and blueprint contents before writing anything to disk.
- [x] Roll back partially created projects when a write or script fails; add `--force` and `--keep-on-error`.
- [ ] Add `init --into <dir>` to choose the output directory.
- [ ] Require confirmation before running blueprint scripts, with `--yes` and `--skip-scripts` escape hatches.
- [ ] Validate blueprints on `import` and refuse to overwrite existing ones without `--force`.
- [ ] Support file contents and `{{project_name}}`-style substitution.
- [ ] Blueprint metadata such as `description`, `author`, and `version`.
- [ ] First-class support for the bundled premade blueprints.
- [ ] Add a Windows test job to CI; Ubuntu already runs the full suite.

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, branch naming, and pull request guidelines.

## License

Released under the [MIT License](LICENSE). Copyright (c) 2026 Renz Frederick Banas.
