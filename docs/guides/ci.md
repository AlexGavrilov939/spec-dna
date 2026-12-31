# The gate in CI

This page lets you run `spec-dna check` on each pull request, so that a new error fails the job.

## The job

Run the gate against the merge base. `spec-dna init` writes this GitHub Actions job, with your base branch in place of `main`. The job installs the pinned version in one of 2 ways:

- If `spec-dna.toml` has the sum of the Linux asset in `[spec-dna-sha256]` and no `install-source`, the job downloads that asset and verifies its SHA-256 sum. A different sum stops the job.
- Otherwise, the job builds the pinned version from source.

The job needs no action other than `actions/checkout`. It needs no token and no cache.

```yaml
name: Specs
on: pull_request
permissions: {}
jobs:
  spec-dna:
    runs-on: ubuntu-24.04
    permissions:
      contents: read
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          fetch-depth: 0
          persist-credentials: false
      - name: Install the pinned spec-dna
        run: |
          pin=$(sed -n 's/^spec-dna = "\(.*\)"/\1/p' spec-dna.toml)
          src=$(sed -n 's/^install-source = "\(.*\)"/\1/p' spec-dna.toml)
          asset="spec-dna-$pin-x86_64-unknown-linux-gnu"
          sum=$(sed -n "s/^\"$asset\" = \"\(.*\)\"/\1/p" spec-dna.toml)
          if [ -z "$src" ] && [ -n "$sum" ]; then
            curl --fail --silent --show-error --location --output "$RUNNER_TEMP/$asset" "https://github.com/AlexGavrilov939/spec-dna/releases/download/v$pin/$asset"
            echo "$sum  $RUNNER_TEMP/$asset" | sha256sum --check -
            install -D -m 755 "$RUNNER_TEMP/$asset" "$HOME/.local/bin/spec-dna"
            echo "$HOME/.local/bin" >> "$GITHUB_PATH"
          else
            cargo install --locked --git "${src:-https://github.com/AlexGavrilov939/spec-dna}" --tag "v$pin" spec-dna
          fi
      - run: spec-dna check --base "origin/${GITHUB_BASE_REF:-main}"
```

For a private `install-source`, give the job read access to it, for example with a deploy key.

For the evals skeleton, `init` writes a second workflow, `.github/workflows/agent-evals.yml`. [evals.md](../evals.md) describes it.

`spec-dna init` writes this job when the repository has GitHub Actions. On another CI system, install the pinned version and run `spec-dna check --base origin/<main branch>` with the full git history.

The job runs no tests. To make a passed test case the proof, add a test job and [turn test reports on](test-reports.md).

## The gate with no change process

For the checks only, with no change process, agent harness or eval files, put these 3 lines into a file outside the repository:

```toml
change-policy = "none"
harness = "none"
evals = "none"
```

Then run `spec-dna init --answers <file>`, and commit what it wrote. `check` then gates your documents: broken links, the locked text of accepted decisions and size budgets. With `change-policy = "none"`, it does not stop a requirement that loses force or is removed.

## Pin the sums

`init` pins the version with `spec-dna = "<version>"`. To pin the sums of the binaries too, first commit the result of `init`. Save `spec-dna-pin.toml` of the release in the folder above the repository, and verify it with `gh attestation verify`. The command prints nothing when its output goes to a file or a pipe, so check its exit code (0 means verified).

Then run `spec-dna upgrade --pin-file ../spec-dna-pin.toml`. The command adds the table `[spec-dna-sha256]` to the end of `spec-dna.toml`, and it changes no other file. You can remove the lines of the targets that your team does not use. Commit the result in a commit that changes only `spec-dna.toml`. A configuration change is a change of its own (SD503).

With the sums, the CI job above downloads the release binary and verifies it. The message of a version mismatch gives the URL and the sum of the pinned binary. `check` validates the table. Each key must be an asset of the pinned version. Each sum must have 64 lowercase hexadecimal characters.

## Make the job required

A job that is not required stops nothing. In the branch protection of your code host, require the job, and require a review of each change of `spec-dna.toml`.

Next: [The system model](system-model.md).
