use std::env;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: cargo xtask build [engine] [dotnet] [cpp]
       cargo xtask test [engine]";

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
        "test" if parts.is_empty() || parts == ["engine"] => {
            execute(Command::new("cargo").args(["test", "--workspace", "--locked", "--release"]))
        }
        "build" => {
            let targets = ["engine", "dotnet", "cpp"];
            if let Some(unknown) = parts.iter().find(|part| !targets.contains(&part.as_str())) {
                return Err(format!("unknown build target '{unknown}'\n{USAGE}"));
            }
            let selected =
                |target: &str| parts.is_empty() || parts.iter().any(|part| part == target);
            if selected("engine") {
                execute(Command::new("cargo").args([
                    "build", "--locked", "--release", "-p", "domleaf-native",
                ]))?;
            }
            if selected("dotnet") {
                execute(Command::new("dotnet").args([
                    "build", "hosts/dotnet/src/Domleaf", "-c", "Release",
                ]))?;
            }
            if selected("cpp") {
                build_cpp()?;
            }
            Ok(())
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn build_cpp() -> Result<(), String> {
    let programs =
        env::var_os("ProgramFiles(x86)").ok_or("Cannot locate the Visual Studio Installer.")?;
    let vswhere = PathBuf::from(programs).join("Microsoft Visual Studio/Installer/vswhere.exe");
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
        "hosts/cpp/DomleafCpp.vcxproj",
        "/p:Configuration=Release",
        "/p:Platform=x64",
    ]))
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
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .status()
        .map_err(|error| format!("cannot start '{line}': {error}"))?;
    match status.success() {
        true => Ok(()),
        false => Err(format!("'{line}' failed with {status}")),
    }
}
