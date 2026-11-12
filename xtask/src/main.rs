use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: cargo xtask build [engine] [dotnet] [samples]
       cargo xtask test [engine] [dotnet]";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let (command, parts) = args.split_first().ok_or(USAGE)?;
    match command.as_str() {
        "build" => {
            let parts = select(parts, &["engine", "dotnet", "samples"])?;
            if parts.contains(&"engine") || parts.contains(&"samples") {
                build_engine()?;
            }
            if parts.contains(&"dotnet") {
                build_sharp()?;
            }
            if parts.contains(&"samples") {
                build_samples()?;
            }
            Ok(())
        }
        "test" => {
            let parts = select(parts, &["engine", "dotnet"])?;
            if parts.contains(&"engine") {
                cargo(&["test", "--workspace"])?;
            }
            if parts.contains(&"dotnet") {
                build_engine()?;
                dotnet(&[
                    "test",
                    "hosts/dotnet/tests/Domleaf.Tests.csproj",
                    "-c",
                    "Release",
                ])?;
            }
            Ok(())
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn select<'a>(requested: &'a [String], known: &[&'a str]) -> Result<Vec<&'a str>, String> {
    if requested.is_empty() {
        return Ok(known.to_vec());
    }
    requested
        .iter()
        .map(|part| match known.contains(&part.as_str()) {
            true => Ok(part.as_str()),
            false => Err(format!("unknown part '{part}'\n{USAGE}")),
        })
        .collect()
}

fn build_engine() -> Result<(), String> {
    cargo(&["build", "--release", "--package", "domleaf-native"])
}

fn build_sharp() -> Result<(), String> {
    dotnet(&["build", "hosts/dotnet/src/Domleaf", "-c", "Release"])?;
    dotnet(&[
        "build",
        "hosts/dotnet/src/Domleaf.Generators",
        "-c",
        "Release",
    ])
}

fn build_samples() -> Result<(), String> {
    let mut samples: Vec<PathBuf> = fs::read_dir(root().join("samples"))
        .map_err(|error| format!("cannot read samples: {error}"))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .collect();
    samples.sort();
    for sample in samples {
        let project = fs::read_dir(&sample)
            .map_err(|error| format!("cannot read {}: {error}", sample.display()))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .find(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "csproj")
            })
            .ok_or_else(|| format!("{} has no project of a known kind", sample.display()))?;
        dotnet(&["publish", &project.to_string_lossy(), "-c", "Release"])?;
    }
    Ok(())
}

fn cargo(args: &[&str]) -> Result<(), String> {
    execute(Command::new("cargo").args(args))
}

fn dotnet(args: &[&str]) -> Result<(), String> {
    let mut command = Command::new("dotnet");
    command.args(args);
    if let Some(installer) = env::var_os("ProgramFiles(x86)")
        .map(|programs| Path::new(&programs).join("Microsoft Visual Studio/Installer"))
        .filter(|installer| installer.is_dir())
    {
        let paths = env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .chain([installer])
            .collect::<Vec<_>>();
        command.env(
            "PATH",
            env::join_paths(paths).map_err(|error| error.to_string())?,
        );
    }
    execute(&mut command)
}

fn execute(command: &mut Command) -> Result<(), String> {
    let line = format!(
        "{} {}",
        command.get_program().to_string_lossy(),
        command
            .get_args()
            .map(|arg| arg.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
    );
    println!("> {line}");
    let status = command
        .current_dir(root())
        .status()
        .map_err(|error| format!("cannot start '{line}': {error}"))?;
    match status.success() {
        true => Ok(()),
        false => Err(format!("'{line}' failed with {status}")),
    }
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives inside the repository")
}
