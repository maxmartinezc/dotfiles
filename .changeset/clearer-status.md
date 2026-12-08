---
default: patch
---

# A clearer status view

`status` stands apart from the shell prompts: blank lines around it, and each section
opens with its bold title in a rule (`── Status ──`). It has colors for what is
fine (green), what needs you (yellow) and what is wrong (red), and the list of changes
lines up with the table. Each thing is said once. Paths in your home folder show as
`~/…` in every command. Colors appear only in a terminal; set `NO_COLOR` to turn them off.
