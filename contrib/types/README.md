# Optional types

Types in this tree are official packages. The binary embeds each one. `mnemic init` does not copy them into a vault.

Run `mnemic type add shadow` to install the shadow type. That writes `types/shadow.toml`, `types/shadow/package.toml`, and `types/shadow/skill/**` when a file is missing, leaves a file whose bytes match, and refuses the whole install when a file differs.

The package layout is `<name>/<name>.toml`, an optional `skill/` directory, and repository-only `fixtures/` and `README.md`. `shadow/` is the shadow type.
