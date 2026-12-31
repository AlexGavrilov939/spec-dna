//! The command `system build` (ADR 0063): it validates the LikeC4 model, writes
//! its JSON export and writes the stamp next to the export. The checks of the
//! next change read the export and the stamp with `read_stamp`.

use crate::config::Config;
use crate::hash;
use crate::json::{self, Value};
use crate::repo::{Fatal, Repo};
use std::path::Path;
use std::process::{Command, Stdio};

const STAMP_HEADER: &str = "spec-dna-system-stamp 1";
const SOURCES_HEADER: &str = "spec-dna-system 1\n";

/// The stamp of an export: the hash of the sources, the version of the table
/// `[system]` and the hash of the export bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub sources: String,
    pub likec4: String,
    pub export: String,
}

impl Stamp {
    pub fn render(&self) -> String {
        format!(
            "{STAMP_HEADER}\nsources {}\nlikec4 {}\nexport {}\n",
            self.sources, self.likec4, self.export
        )
    }
}

fn is_hash(v: &str) -> bool {
    v.len() == 16 && v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Reads the text of a stamp. It refuses a text that is not in the form that
/// `Stamp::render` writes.
#[allow(dead_code)] // The checks of the next change call it.
pub fn read_stamp(text: &str) -> Result<Stamp, String> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    if lines.next() != Some(STAMP_HEADER) {
        return Err(format!("the first line is not `{STAMP_HEADER}`"));
    }
    let mut value = |key: &str| -> Result<String, String> {
        let line = lines.next().unwrap_or("");
        match line.strip_prefix(key).and_then(|r| r.strip_prefix(' ')) {
            Some(v) if !v.is_empty() && !v.contains(char::is_whitespace) => Ok(v.to_string()),
            _ => Err(format!("the line `{key}` is absent or has no value")),
        }
    };
    let stamp = Stamp {
        sources: value("sources")?,
        likec4: value("likec4")?,
        export: value("export")?,
    };
    if !is_hash(&stamp.sources) || !is_hash(&stamp.export) {
        return Err("a hash is not 16 hexadecimal digits".to_string());
    }
    if lines.any(|l| !l.is_empty()) {
        return Err("the stamp has a line after `export`".to_string());
    }
    Ok(stamp)
}

/// True for a source of the model: a `.c4` or `.likec4` file, or a file named
/// `likec4.config.json`, below the folder `model`.
fn is_source(model: &str, path: &str) -> bool {
    let Some(rest) = path.strip_prefix(model).and_then(|r| r.strip_prefix('/')) else {
        return false;
    };
    let name = rest.rsplit('/').next().unwrap_or(rest);
    name == "likec4.config.json" || name.ends_with(".c4") || name.ends_with(".likec4")
}

/// The hash of the sources of the model: the files that git tracks or does not
/// ignore, sorted by path, as the lines `<path> <hash of the bytes>`.
pub fn sources_hash(repo: &Repo, model: &str) -> Result<String, String> {
    let files = repo.git.list_worktree(&[format!(":(literal){model}")])?;
    let mut text = SOURCES_HEADER.to_string();
    for path in files.iter().filter(|p| is_source(model, p)) {
        match std::fs::read(repo.root.join(path)) {
            Ok(bytes) => text.push_str(&format!("{path} {}\n", hex(&bytes))),
            // A tracked file that is deleted is no source.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot read `{path}`: {e}")),
        }
    }
    Ok(hex(text.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    hash::hex(&hash::hash_bytes(bytes))
}

/// What a build wrote.
pub struct Built {
    pub export: String,
    pub stamp: String,
    pub likec4: String,
    pub sources: String,
    pub export_hash: String,
    pub elements: usize,
}

/// Runs LikeC4 with `args` from the root of the repository. The output of
/// LikeC4 goes to the standard error, and only if the run fails.
fn run_likec4(repo: &Repo, version: &str, args: &[&str]) -> Result<(), Fatal> {
    let (mut cmd, shown) = match std::env::var_os("SPEC_DNA_LIKEC4") {
        Some(program) => {
            let shown = program.to_string_lossy().into_owned();
            (Command::new(program), shown)
        }
        None => {
            let mut c = Command::new("npx");
            c.args(["--yes", &format!("likec4@{version}")]);
            (c, format!("npx --yes likec4@{version}"))
        }
    };
    let out = cmd
        .args(args)
        .current_dir(&repo.root)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            Fatal::Io(format!(
                "cannot start `{shown}`: {e}; install Node 22.24.0 or later, or set SPEC_DNA_LIKEC4 to a LikeC4 executable"
            ))
        })?;
    if out.status.success() {
        return Ok(());
    }
    eprint!("{}", String::from_utf8_lossy(&out.stdout));
    eprint!("{}", String::from_utf8_lossy(&out.stderr));
    let how = match out.status.code() {
        Some(c) => format!("exited with code {c}"),
        None => "was ended by a signal".to_string(),
    };
    Err(Fatal::Refused(format!(
        "`{shown} {}` {how}; the export and the stamp did not change",
        args[0]
    )))
}

/// Does the steps of `system build` (rule 3 of its spec).
pub fn build(repo: &Repo, config: &Config) -> Result<Built, Fatal> {
    let sys = config.system.clone().unwrap_or_default();
    let Some(version) = sys.likec4.clone() else {
        return Err(Fatal::Config(
            "`spec-dna system build` needs `[system] likec4` in spec-dna.toml: the version of LikeC4 to run, such as `likec4 = \"1.62.0\"`"
                .to_string(),
        ));
    };
    let stamp_rel = format!("{}.stamp", sys.export);
    // The build writes the export and the stamp, so git must not track them.
    let tracked = repo.git.ls_files().map_err(Fatal::Io)?;
    for path in [sys.export.as_str(), stamp_rel.as_str()] {
        if tracked.iter().any(|t| t.0 == path) {
            return Err(Fatal::Config(format!(
                "`{path}` is a file that git tracks, and `system build` would replace it; set `[system] export` to a path that git does not track, such as `.spec-dna/system.json`"
            )));
        }
    }
    // The model is read, so a link in its path is refused too.
    let paths = [sys.export.as_str(), stamp_rel.as_str(), sys.model.as_str()];
    crate::mv::refuse_links(repo, "system build", paths)?;
    // The hash comes before the run, so a source that changes during the run
    // makes the stamp stale, not false.
    let sources = sources_hash(repo, &sys.model).map_err(Fatal::Io)?;
    let full = repo.root.join(&sys.export);
    let dir = full.parent().unwrap_or(&repo.root);
    std::fs::create_dir_all(dir).map_err(|e| Fatal::Io(format!("{}: {e}", sys.export)))?;
    // LikeC4 adds `.json` to an output name that has another suffix.
    let tmp = dir.join(format!(".spec-dna-system-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let exported = run_likec4(repo, &version, &["validate", &sys.model]).and_then(|()| {
        let tmp_arg = tmp.to_string_lossy();
        let args = [
            "export",
            "json",
            "--skip-layout",
            "-o",
            &tmp_arg,
            &sys.model,
        ];
        run_likec4(repo, &version, &args)?;
        std::fs::read(&tmp).map_err(|e| Fatal::Io(format!("cannot read the export of LikeC4: {e}")))
    });
    let _ = std::fs::remove_file(&tmp);
    let bytes = exported?;
    let elements = count_elements(&bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let write = |path: &Path, text: &str| {
        crate::mv::write_file(path, text)
            .map_err(|e| Fatal::Io(format!("cannot write `{}`: {e}", path.display())))
    };
    // A failed write of the stamp puts the old export back (or removes the new
    // one), so a failed build leaves the old pair.
    let old = std::fs::read(&full).ok();
    write(&full, &text)?;
    let stamp = Stamp {
        sources: sources.clone(),
        likec4: version.clone(),
        export: hex(&bytes),
    };
    if let Err(e) = write(&repo.root.join(&stamp_rel), &stamp.render()) {
        match old.map(|b| crate::mv::write_temp(dir, &b)) {
            Some(Ok(tmp)) => {
                let _ = std::fs::rename(&tmp, &full).inspect_err(|_| {
                    let _ = std::fs::remove_file(&tmp);
                });
            }
            _ => {
                let _ = std::fs::remove_file(&full);
            }
        }
        return Err(e);
    }
    warn_unignored(repo, &[&sys.export, &stamp_rel]);
    Ok(Built {
        export: sys.export,
        stamp: stamp_rel,
        likec4: version,
        sources,
        export_hash: stamp.export,
        elements,
    })
}

/// The number of elements of an export. The export must be JSON with an object
/// `elements`.
fn count_elements(bytes: &[u8]) -> Result<usize, Fatal> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Fatal::Refused("the export of LikeC4 is not UTF-8 text".to_string()))?;
    let value = json::parse(text)
        .map_err(|e| Fatal::Refused(format!("the export of LikeC4 is not valid JSON: {e}")))?;
    match value.get("elements") {
        Value::Obj(fields) => Ok(fields.len()),
        _ => Err(Fatal::Refused(
            "the export of LikeC4 has no object `elements`; the export and the stamp did not change"
                .to_string(),
        )),
    }
}

/// Warns if git tracks one of the files, or does not ignore it.
fn warn_unignored(repo: &Repo, files: &[&str]) {
    let specs: Vec<String> = files.iter().map(|f| format!(":(literal){f}")).collect();
    let listed = repo.git.list_worktree(&specs).unwrap_or_default();
    if !listed.is_empty() {
        eprintln!(
            "spec-dna: warning: git does not ignore {}; add the line `/{}*` to `.gitignore`",
            listed
                .iter()
                .map(|f| format!("`{f}`"))
                .collect::<Vec<_>>()
                .join(" and "),
            files[0]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp() -> Stamp {
        Stamp {
            sources: "0123456789abcdef".to_string(),
            likec4: "1.62.0".to_string(),
            export: "fedcba9876543210".to_string(),
        }
    }

    #[test]
    fn rule_5_a_stamp_reads_back_as_it_was_written() {
        assert_eq!(read_stamp(&stamp().render()), Ok(stamp()));
        let crlf = stamp().render().replace('\n', "\r\n");
        assert_eq!(read_stamp(&crlf), Ok(stamp()));
    }

    #[test]
    fn rule_5_read_stamp_refuses_a_bad_stamp() {
        let good = stamp().render();
        let bad = [
            String::new(),
            good.replace("stamp 1", "stamp 2"),
            good.replace("sources 0123456789abcdef\n", ""),
            good.replace("0123456789abcdef", "0123456789ABCDEF"),
            good.replace("fedcba9876543210", "fedcba98"),
            good.replace("likec4 1.62.0", "likec4 "),
            good.replace("likec4 1.62.0", "likec4 1 2"),
            format!("{good}extra 1\n"),
        ];
        for text in bad {
            assert!(read_stamp(&text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn rule_5_a_source_is_a_c4_file_a_likec4_file_or_the_config_file() {
        for p in [
            "m/a.c4",
            "m/x/a.likec4",
            "m/likec4.config.json",
            "m/x/likec4.config.json",
        ] {
            assert!(is_source("m", p), "{p}");
        }
        for p in ["m/a.md", "m/a.c4.bak", "m/other.json", "a.c4", "mm/a.c4"] {
            assert!(!is_source("m", p), "{p}");
        }
    }
}
