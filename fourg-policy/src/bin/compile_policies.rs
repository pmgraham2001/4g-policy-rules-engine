use std::fs;
use std::path::{Path, PathBuf};

use clap::Parser;
use fourg_policy::loader::load_policy_bundle;
use fourg_policy::nl::{compile, CompileError, CompileOptions};

#[derive(Parser, Debug)]
#[command(
    name = "compile-policies",
    about = "Compile natural-language 4G policy files into YAML bundles"
)]
struct Args {
    /// Input .txt policy file or directory containing .txt files
    #[arg(short, long)]
    input: PathBuf,

    /// Output YAML file or directory (required)
    #[arg(short, long)]
    output: PathBuf,

    /// Validate output by loading it back through the policy loader
    #[arg(long, default_value_t = true)]
    validate: bool,
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), CompileError> {
    let args = Args::parse();

    if args.input.is_dir() {
        compile_directory(&args.input, &args.output, args.validate)?;
    } else {
        compile_file(&args.input, &args.output, args.validate)?;
    }

    Ok(())
}

fn compile_directory(input: &Path, output: &Path, validate: bool) -> Result<(), CompileError> {
    fs::create_dir_all(output).map_err(|err| CompileError::General {
        message: format!("failed to create output directory: {err}"),
    })?;

    for entry in fs::read_dir(input).map_err(|err| CompileError::General {
        message: format!("failed to read input directory: {err}"),
    })? {
        let entry = entry.map_err(|err| CompileError::General {
            message: format!("failed to read directory entry: {err}"),
        })?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("txt") {
            continue;
        }

        let file_name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("policy");
        let out_path = output.join(format!("{file_name}.yaml"));
        compile_file(&path, &out_path, validate)?;
        println!("compiled {} -> {}", path.display(), out_path.display());
    }

    Ok(())
}

fn compile_file(input: &Path, output: &Path, validate: bool) -> Result<(), CompileError> {
    let source = fs::read_to_string(input).map_err(|err| CompileError::General {
        message: format!("failed to read {}: {err}", input.display()),
    })?;

    let bundle_name = input
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::to_string);

    let bundle = compile(
        &source,
        &CompileOptions {
            bundle_name,
            bundle_version: None,
        },
    )?;

    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|err| CompileError::General {
            message: format!("failed to create output directory: {err}"),
        })?;
    }

    let yaml = serde_yaml::to_string(&bundle).map_err(|err| CompileError::General {
        message: format!("failed to serialize YAML: {err}"),
    })?;

    fs::write(output, yaml).map_err(|err| CompileError::General {
        message: format!("failed to write {}: {err}", output.display()),
    })?;

    if validate {
        load_policy_bundle(output).map_err(|err| CompileError::General {
            message: format!("compiled policy failed validation: {err}"),
        })?;
    }

    if !input.is_dir() {
        println!("compiled {} -> {}", input.display(), output.display());
    }

    Ok(())
}
