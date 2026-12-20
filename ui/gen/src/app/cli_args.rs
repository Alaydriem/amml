use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::error::GenError;
use crate::model::Owner;

/// `amml-ui-gen --tokens <path> --ownership <path> --out <crate>=<dir> [--out ...] [--check]`
///
/// `--kit-out <dir>` is `--out amml-ui=<dir>` and `--studio-out <dir>` is `--out amml-studio-ui=<dir>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliArgs {
    pub tokens: PathBuf,
    pub ownership: PathBuf,
    /// The output folder of each owner crate.
    pub outs: BTreeMap<Owner, PathBuf>,
    /// Write nothing; list what would change.
    pub check: bool,
}

impl CliArgs {
    pub const USAGE: &'static str =
        "usage: amml-ui-gen --tokens <path> --ownership <path> --out <crate>=<dir> [--out <crate>=<dir> ...] [--check]";

    /// The arguments after the program name.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, GenError> {
        let usage = |problem: &str| GenError::Usage { message: format!("{problem}\n{}", Self::USAGE) };
        let (mut tokens, mut ownership, mut check) = (None, None, false);
        let mut outs: BTreeMap<Owner, PathBuf> = BTreeMap::new();
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            if flag == "--check" {
                check = true;
                continue;
            }
            let value = match flag.as_str() {
                "--tokens" | "--ownership" | "--out" | "--kit-out" | "--studio-out" => {
                    args.next().ok_or_else(|| usage(&format!("`{flag}` needs a value")))?
                }
                other => return Err(usage(&format!("unknown argument `{other}`"))),
            };
            let (owner, dir) = match flag.as_str() {
                "--tokens" => {
                    tokens = Some(PathBuf::from(value));
                    continue;
                }
                "--ownership" => {
                    ownership = Some(PathBuf::from(value));
                    continue;
                }
                "--kit-out" => (Owner::kit(), PathBuf::from(value)),
                "--studio-out" => (Owner::studio(), PathBuf::from(value)),
                _ => match value.split_once('=') {
                    Some((name, dir)) if !name.is_empty() && !dir.is_empty() => (Owner::new(name), PathBuf::from(dir)),
                    _ => return Err(usage(&format!("`--out {value}` must be <crate>=<dir>"))),
                },
            };
            if outs.insert(owner.clone(), dir).is_some() {
                return Err(usage(&format!("more than one output folder for {}", owner.name())));
            }
        }
        if outs.is_empty() {
            return Err(usage("missing --out"));
        }
        Ok(Self {
            tokens: tokens.ok_or_else(|| usage("missing --tokens"))?,
            ownership: ownership.ok_or_else(|| usage("missing --ownership"))?,
            outs,
            check,
        })
    }
}
