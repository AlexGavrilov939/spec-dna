---
status: accepted
class: higher-risk
---
# The runner of LikeC4: the key command

## Intent

A project can name the program that runs LikeC4 with the key `[system] command`, for example a script that runs LikeC4 in a container. The program takes the same arguments as `likec4`. The environment variable `SPEC_DNA_LIKEC4` stays as an override. When `npx` refuses to run because the project pins another Node version (`EBADDEVENGINES`), the message says so and names the key. The page of the system model gets a section "LikeC4 in a container". This is change 2 of 4 of [ADR 0064](../../adr/0064-the-system-model-in-a-real-project.md).

## Why now

2 private projects pin a Node version in `devEngines`, so `npx` refuses to run LikeC4 there, and the only way out was the environment variable.

## Out of scope

- A run of LikeC4 that is 1 start: LikeC4 1.62.0 has no option that makes `export json` fail on a broken model, so `system build` starts LikeC4 2 times. The docs say so.
- The draft of a model, and the changes of SD652 and SD653 (changes 3 and 4).
- A tree with no key `command`: it behaves as in 0.12.0, except for the message of the failed `npx`.
