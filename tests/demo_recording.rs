//! Runs `scripts/demo-record.sh` with the built binary and compares the result
//! with the recording in `docs/assets/`. Thus the recording cannot show output
//! that the current version does not give.
#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;

const FILES: [&str; 2] = ["demo.svg", "demo-dark.svg"];

/// Parts of the recording that an empty or a broken run does not have. The
/// text is in its XML form.
const PARTS: [&str; 5] = [
    "</tspan> spec-dna next sensor-timeout<",
    "</tspan> spec-dna finish sensor-timeout<",
    "error SD927",
    "wrote docs/requirements/valves.md",
    "removed docs/intent/sensor-timeout/intent.md",
];

#[test]
fn the_committed_recording_is_the_output_of_the_script() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let made_dir = std::env::temp_dir().join(format!("spec-dna-demo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&made_dir);
    let out = Command::new("bash")
        .arg(root.join("scripts/demo-record.sh"))
        .arg(&made_dir)
        .env("SPEC_DNA", env!("CARGO_BIN_EXE_spec-dna"))
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .expect("bash runs");
    assert!(
        out.status.success(),
        "scripts/demo-record.sh failed:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    for file in FILES {
        let made = std::fs::read_to_string(made_dir.join(file)).expect("the script writes UTF-8");
        for part in PARTS {
            assert!(made.contains(part), "{file} does not contain `{part}`");
        }
        // The first frame shows the first command and its output: the 3 slots of
        // the first screen show from the start, with no typing.
        for slot in ["a", "b", "c"] {
            assert!(
                made.contains(&format!("@keyframes {slot}{{0%{{opacity:1}}")),
                "{file}: the slot {slot} does not show in the first frame"
            );
        }
        assert!(
            !made.contains("@keyframes tb{"),
            "{file}: the first command types"
        );
        // Each line of another screen is hidden with no CSS too, so no 2
        // screens lie on each other.
        for line in made.lines().filter(|l| l.starts_with("<text class=\"")) {
            let first = ["a", "b", "c"]
                .iter()
                .any(|s| line.starts_with(&format!("<text class=\"{s}\"")));
            assert_eq!(line.contains(" opacity=\"0\""), !first, "{file}: {line}");
        }
        let committed =
            std::fs::read_to_string(root.join("docs/assets").join(file)).unwrap_or_default();
        assert!(
            made == committed,
            "docs/assets/{file} differs from the recording of the current binary. To rebuild the \
            2 files, run this in the repository root:\n\n  cargo build && \
            SPEC_DNA=target/debug/spec-dna scripts/demo-record.sh\n\n\
            With CARGO_TARGET_DIR, give the path of the binary in that folder. Then look at the \
            images before you commit them."
        );
    }
    let _ = std::fs::remove_dir_all(&made_dir);
}
