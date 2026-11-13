use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: cargo xtask build [engine] [dotnet] [samples] [cpp-taskmrg]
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
            let parts = if parts.is_empty() {
                vec!["engine", "dotnet", "samples"]
            } else {
                select(parts, &["engine", "dotnet", "samples", "cpp-taskmrg"])?
            };
            if parts.contains(&"engine")
                || parts.contains(&"samples")
                || parts.contains(&"cpp-taskmrg")
            {
                build_engine()?;
            }
            if parts.contains(&"dotnet") {
                dotnet(&["build", "hosts/dotnet/src/Domleaf", "-c", "Release"])?;
            }
            if parts.contains(&"samples") {
                dotnet(&[
                    "publish",
                    "samples/dotnet-taskmgr/Taskmgr.csproj",
                    "-c",
                    "Release",
                ])?;
            }
            if parts.contains(&"cpp-taskmrg") {
                build_cpp_sample()?;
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

fn build_cpp_sample() -> Result<(), String> {
    let vswhere = visual_studio_installer()
        .map(|path| path.join("vswhere.exe"))
        .ok_or("Cannot locate the Visual Studio Installer.")?;
    let output = Command::new(vswhere)
        .args([
            "-latest",
            "-products",
            "*",
            "-version",
            "[18.0,19.0)",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-find",
            "MSBuild/Current/Bin/amd64/MSBuild.exe",
            "-utf8",
        ])
        .output()
        .map_err(|error| format!("cannot locate MSBuild: {error}"))?;
    let path = String::from_utf8(output.stdout)
        .map_err(|error| format!("invalid MSBuild path: {error}"))?;
    if !output.status.success() || path.trim().is_empty() {
        return Err("Visual Studio 2026 with the MSVC x64 tools is required.".to_owned());
    }
    execute(Command::new(path.trim()).args([
        "samples/cpp-taskmrg/TaskmgrCpp.vcxproj",
        "/p:Configuration=Release",
        "/p:Platform=x64",
    ]))
}

fn cargo(args: &[&str]) -> Result<(), String> {
    execute(Command::new("cargo").args(args))
}

fn dotnet(args: &[&str]) -> Result<(), String> {
    let mut command = Command::new("dotnet");
    command.args(args);
    if let Some(installer) = visual_studio_installer().filter(|installer| installer.is_dir()) {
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

fn visual_studio_installer() -> Option<PathBuf> {
    env::var_os("ProgramFiles(x86)")
        .map(|programs| PathBuf::from(programs).join("Microsoft Visual Studio/Installer"))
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
