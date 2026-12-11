//! Runs `scripts/site.py links`: each relative link of a Markdown file names a
//! file of the repository and, with a fragment, a heading of it. The workflow
//! `.github/workflows/pages.yml` also builds the site and checks its links.
#![cfg(unix)]

use std::process::Command;

#[test]
fn each_relative_link_of_the_pages_resolves() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/site.py");
    let out = Command::new("python3")
        .arg("-I")
        .arg(script)
        .arg("links")
        .output()
        .expect("python3 runs");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
