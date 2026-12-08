# Optional types

Types in this tree are not part of the compiled pack. `mnemic init` never copies them. The mnemic binary embeds each package in this folder and reports it from `mnemic type list`.

A vault opts in by the copy rule. Copy `contrib/types/<name>/<name>.toml` into `<vault>/types/` when that file is missing. Leave the vault file when its bytes match the shipped file. Never overwrite a file that differs. Report that path instead. Commit the copy with the vault.

`shadow/` is the shadow type and its skill. Installing the skill onto a harness is a separate step from copying the type file, and this repository does not perform that install.
