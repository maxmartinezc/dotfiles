---
default: patch
---

# Every command opens with a header

Each command's output opens with its name in a rule (`── Sync ──`, `── Link (dry run) ──`)
with a blank line before and after, like `status`. `link` says in plain words what it moves
and links, and, for a folder, what happens to the files already linked inside it. `sync`
says what it saved before saying the repository is up to date.
