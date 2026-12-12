---
status: accepted
class: routine
---
# Release 0.9.3

## Intent

Publish spec-dna 0.9.3 from the release candidate `07337bf6`, with 5 small corrections that a trial of the candidate asked for. 2 sentences of the front page say more exactly what the gate stops and what it allows. 3 terms link to the glossary. The section `Update` says where the pin file comes from. 2 messages of `check` name the cause better. The users of 0.9.2 get the tag, the binaries, `SHA256SUMS` and the attestations.

## Why now

A project ran a trial of the candidate: it replayed 20 merged pull requests with no false SD205 or SD915, and `check` caught each bypass attempt. The verdict is "tag: yes".

## Out of scope

- A new diagnostic code, severity, command or configuration key.
- The other findings of the trial. Each one gets an issue for the next release.
- A publication to crates.io and a run that spends on evals.
