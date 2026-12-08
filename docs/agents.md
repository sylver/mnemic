# Agent assets

Agent instructions for a mnemic vault live in `plugins/mnemic/skills/mnemic/`. `SKILL.md` is the skill an agent loads. `references/contract.md` and `references/types.md` are generated views of the envelope codes and the embedded core pack. The skill links only those two files.

`cargo run -p mnemic-core --bin mnemic-contract` resolves the workspace root from the crate manifest, then writes four files from any working directory:

- `docs/contract/check.md`
- `docs/contract/check.schema.json`
- `plugins/mnemic/skills/mnemic/references/contract.md`
- `plugins/mnemic/skills/mnemic/references/types.md`

An optional output directory replaces the `docs/contract` location only. The skill references still land under the workspace root.

`cargo run -p mnemic --bin mnemic-readme` rewrites the `## Commands` bullets in `README.md` between the `mnemic-readme` marker comments. Each bullet is one clap leaf (a full path such as `type list` when a command nests) and that leaf's `about`. CI on `ubuntu-latest` runs the generator and `git diff --exit-code`. There is no cargo test for that sync.

`crates/mnemic-core/tests/contract_drift.rs` reads those committed files and fails with the file name when the bytes differ from the renderers. Skills point at `mnemic <verb> --help` and at `mnemic skill --reference contract` (and `types`) for commands, flags, codes, exits, and success `data`. They cover when and why, and they do not copy the CLI contract. `crates/mnemic/tests/skill_cmd.rs` runs the binary for `mnemic skill` outside a vault, `mnemic skill --reference types --json`, an unknown `--reference`, `mnemic skill <type>` against a vault snapshot, and `mnemic <verb> --help` exiting 0. A clap `CommandFactory` test checks that every argument has help text. Those tests check program behavior and the presence of help text. They do not assert on skill, Markdown, or help wording.

`mnemic skill <type>` prints `types/<type>/skill/SKILL.md` from the vault. `--reference` with a type names a file under that `skill/` directory. The core skill tells an agent to run `mnemic type list --json` (an `available` row is a type that can be installed) and `mnemic skill <type>` for an installed type with a skill, and points at `mnemic type list --help` and `mnemic skill --help` for usage.
