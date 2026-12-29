---
status: accepted
class: routine
---
# A requirement with a test in a draft document

## Intent

After `finish`, a document of requirements that received `ADD` lines can still be `draft`. The evidence gate (SD608 and the codes of the reports) runs only for an `active` document, so it skips the requirements of a `draft` document with no message. A test with a `covers:` tag then proves nothing, and the author does not know it.

This change adds 3 messages. It changes no status, no gate and no existing output.

- `finish` prints one note that names each document of requirements that received `ADD` lines and is still `draft` in the result. The note gives the count of added requirements and says to set `status: active` when the requirements need evidence.
- `check` gives a new warning, SD625 `draft-evidence-unchecked`, for a `draft` document that holds a requirement with a full `covers:` tag. It gives one warning for each document. It is new against the base, and `check --all` shows it for the whole tree. It is a warning in `standard` and `strict`, and it is off in `lite`.
- `status` names the `draft` documents of its line `drafts:`, in the text and in the JSON, and keeps the old text and the old keys.

## Why now

0.10.3 gives no sign of the hole. The line `drafts:` of `status` gives a count, and it names no document. Here the check passes, with 0 new warnings, while the evidence of the requirements is not checked.

## Out of scope

- A change of the status of a document by `finish`. The owner of the document sets `status: active`.
- A change of the gate: a `draft` document stays out of the evidence gate.
- A key `notes` in `finish --json`. That output carries no note today.
