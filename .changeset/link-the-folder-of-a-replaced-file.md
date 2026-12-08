---
default: minor
---

# Files that apps save by replacing them

Some apps save a file by writing a new one over it, which turns its link into a regular
file. `status` now says so (instead of a plain "not linked") and suggests linking the
file's folder, which keeps working across the app's saves. `dotfiles link FOLDER` takes in
the entries already linked inside the folder, keeping the newer file an app wrote and
putting the repository's older copy in the backup. `repair` warns when it sets aside a file
that differs from the repository's copy, and says where it is and how to keep it.
