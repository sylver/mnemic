use std::path::PathBuf;

use clap::{Parser, Subcommand};

const JSON_HELP: &str = "Print the JSON envelope. Fields are ok, error, and data. Exit 0 is success, 1 is IO, 2 is usage or findings, and 75 is LOCK_HELD. Codes and success data: mnemic skill --reference contract.";

const VAULT_HELP: &str = "Vault root. --vault is exact (no walk). Without it, resolution is the current directory, then parents, then the use default. check PATH walks from that path and does not use the default. init does not walk to a parent and does not use the default.";

const INIT_VAULT_HELP: &str = "Target directory. --vault is exact (no walk) and init does not use the use default. Without --vault, other commands resolve the current directory, then parents, then the use default. check PATH walks from that path and does not use the default. init does not walk to a parent.";

const ROOT_LONG_ABOUT: &str = "\
Mnemic vault CLI.

Pass --json on every call. The JSON envelope fields are ok, error, and data.
Exit 0 is success. Exit 1 is IO. Exit 2 is usage or findings. Exit 75 is LOCK_HELD.
Codes, exits, and success data: mnemic skill --reference contract.
Core types: mnemic skill --reference types.";

#[derive(Parser)]
#[command(name = "mnemic", version, about = "Mnemic", long_about = ROOT_LONG_ABOUT)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Check core frontmatter in a vault or one note.
    Check {
        /// File or directory to check. Defaults to the vault root. Walks from this path and does not use the use default.
        path: Option<PathBuf>,
        #[arg(long, help = JSON_HELP)]
        json: bool,
        #[arg(long, help = VAULT_HELP)]
        vault: Option<PathBuf>,
        /// Insert only a missing id, or a missing type when the folder maps to one type. Does not invent other fields.
        #[arg(long)]
        fix: bool,
    },
    /// Scaffold a vault in the target directory.
    Init {
        #[arg(long, help = JSON_HELP)]
        json: bool,
        #[arg(long, help = INIT_VAULT_HELP)]
        vault: Option<PathBuf>,
        /// Actor written into `mnemic.toml` when that file is created. There is no actor environment variable. Agents pass --as on every init.
        #[arg(long = "as")]
        actor: Option<String>,
    },
    /// Append one timeline line to a note.
    Log {
        /// Path, id, slug, or alias.
        note: String,
        /// `YYYY-MM-DD | source | summary` or `YYYY-MM-DD | summary`.
        text: String,
        #[arg(long, help = JSON_HELP)]
        json: bool,
        #[arg(long, help = VAULT_HELP)]
        vault: Option<PathBuf>,
    },
    /// Search parsed notes. Tokens are literal and combined with AND. Zero hits is success.
    Search {
        /// Whitespace-separated tokens. Every token must match. Zero hits is success.
        query: Option<String>,
        /// Exact type name.
        #[arg(long = "type")]
        type_name: Option<String>,
        /// Tag, or a prefix path such as `work` for `work/x`.
        #[arg(long)]
        tag: Option<String>,
        /// Inclusive lower bound on `updated` (ISO date or datetime).
        #[arg(long)]
        since: Option<String>,
        /// Maximum hits. Default 20. Zero or less is a usage error.
        #[arg(long)]
        limit: Option<i64>,
        #[arg(long, help = JSON_HELP)]
        json: bool,
        #[arg(long, help = VAULT_HELP)]
        vault: Option<PathBuf>,
    },
    /// Print one note by id, slug, alias, or vault-relative path.
    Get {
        /// Id, slug, alias, or vault-relative path.
        query: String,
        #[arg(long, help = JSON_HELP)]
        json: bool,
        #[arg(long, help = VAULT_HELP)]
        vault: Option<PathBuf>,
    },
    /// List outgoing links, backlinks, and broken links for one note.
    Links {
        /// Id, slug, alias, or vault-relative path.
        note: String,
        #[arg(long, help = JSON_HELP)]
        json: bool,
        #[arg(long, help = VAULT_HELP)]
        vault: Option<PathBuf>,
    },
    /// Create a note from a type template. A source note needs --path or --url.
    New {
        /// Type name in the loaded pack.
        type_name: String,
        /// Note title. The filename slug is derived from it.
        title: String,
        /// Crockford ULID. Generated when omitted.
        #[arg(long)]
        id: Option<String>,
        /// Actor stored in `created_by`. Overrides `actor` in `mnemic.toml`. There is no actor environment variable. Agents pass --as on every new.
        #[arg(long = "as")]
        actor: Option<String>,
        /// Source locator `path`. A source note needs this or --url (or both). Rejected for every other type.
        #[arg(long)]
        path: Option<String>,
        /// Source locator `url`. A source note needs this or --path (or both). Rejected for every other type.
        #[arg(long)]
        url: Option<String>,
        /// Declared field as `key=value`. Repeat to append list items.
        #[arg(long = "field")]
        field: Vec<String>,
        #[arg(long, help = JSON_HELP)]
        json: bool,
        #[arg(long, help = VAULT_HELP)]
        vault: Option<PathBuf>,
    },
    /// Set declared frontmatter fields on a note.
    Set {
        /// Path, id, slug, or alias.
        note: String,
        /// Declared field as `key=value`. Repeat to build a list.
        #[arg(long = "field")]
        field: Vec<String>,
        /// Append one `strings` or `tags` item as `key=value`.
        #[arg(long = "add")]
        add: Vec<String>,
        #[arg(long, help = JSON_HELP)]
        json: bool,
        #[arg(long, help = VAULT_HELP)]
        vault: Option<PathBuf>,
    },
    /// Move or rename a note and rewrite incoming wikilinks unless --no-rewrite.
    Mv {
        /// Path, id, slug, or alias.
        note: String,
        /// Vault-relative destination file or directory.
        dest: PathBuf,
        /// Leave incoming wikilinks unchanged. Without this flag, mv rewrites them.
        #[arg(long)]
        no_rewrite: bool,
        #[arg(long, help = JSON_HELP)]
        json: bool,
        #[arg(long, help = VAULT_HELP)]
        vault: Option<PathBuf>,
    },
    /// Show or set the default vault.
    Use {
        /// Vault directory. Walks up to the root. Omit to show the current resolution.
        path: Option<PathBuf>,
        /// Remove the default vault.
        #[arg(long, conflicts_with = "path")]
        clear: bool,
        #[arg(long, help = JSON_HELP)]
        json: bool,
    },
    /// List custom types and their status.
    #[command(long_about = "List custom types and their status.\n\n\
            This command is read-only. It does not take the write lock and it does not write the vault.\n\n\
            `list` prints one row per custom type, sorted by name. Core built-in types are omitted. \
            A built-in name overlaid by types/<name>.toml is unmanaged.\n\n\
            Status is one of: available, unmanaged, up-to-date, outdated, edited, invalid.")]
    Type {
        #[arg(long, global = true, help = JSON_HELP)]
        json: bool,
        #[arg(long, global = true, help = VAULT_HELP)]
        vault: Option<PathBuf>,
        #[command(subcommand)]
        command: TypeCommand,
    },
    /// Print the embedded agent skill, or a type's vault skill snapshot.
    #[command(
        long_about = "Print the embedded agent skill, or a type's vault skill snapshot.\n\n\
            With no type, this prints the embedded mnemic skill and does not open a vault. \
            --vault is ignored. No --reference prints SKILL.md. --reference contract prints \
            references/contract.md. --reference types prints references/types.md.\n\n\
            With a type, this prints types/<type>/skill/ from the vault. It is read-only. \
            It does not take the write lock and it does not write. No --reference prints \
            skill/SKILL.md. --reference names another file by its path relative to skill/ \
            (for example FILTER.md). --vault selects the vault. Without --vault, resolution \
            is the current directory, then parents, then the use default.\n\n\
            A symlink under skill/ is not followed and is not listed."
    )]
    Skill {
        /// Type name. Prints that type's skill snapshot from the vault. Omit to print the embedded mnemic skill.
        #[arg(value_name = "type")]
        type_name: Option<String>,
        /// Without a type: `contract` or `types`. With a type: a path relative to that type's skill directory.
        #[arg(long, value_name = "name")]
        reference: Option<String>,
        #[arg(long, help = JSON_HELP)]
        json: bool,
        /// Vault root. Used only when a type is given. --vault is exact (no walk). Without it, resolution is the current directory, then parents, then the use default.
        #[arg(long)]
        vault: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
pub enum TypeCommand {
    /// List each custom type and its status, including --remote.
    #[command(long_about = "List each custom type and its status.\n\n\
            Read-only. Does not take the write lock and does not write the vault.\n\n\
            --json prints the envelope. --vault <dir> selects the vault. Without --vault, \
            resolution is the current directory, then parents, then the use default.\n\n\
            Each row has name, status, source, commit, and has_skill. status is available, \
            unmanaged, up-to-date, outdated, edited, or invalid. upstream is same, newer, or \
            unknown on installed rows. adoptable is present for unmanaged rows. edited_files \
            lists path and change (modified, missing, added). message is present for invalid \
            rows, and for a git row whose remote comparison failed.\n\n\
            --remote fetches each git-sourced type at depth 1 and compares file hashes with \
            the recorded ones. A 40-hex ref is pinned and is not fetched. One fetch failure \
            sets that row to upstream unknown and still prints the other rows. Official rows \
            stay offline.\n\n\
            An unreadable or malformed package.toml is an invalid row, not a fatal error. \
            VAULT_NOT_FOUND, USAGE, and IO are fatal.")]
    List {
        /// Compare git-sourced types with their recorded upstream.
        #[arg(long)]
        remote: bool,
    },
    /// Install an official type, or a git package (--path, --ref, --trust).
    #[command(
        long_about = "Install an official type, or a package from a git repository.\n\n\
            A plain name matches [a-z0-9][a-z0-9_-]* and installs that embedded official type. \
            Any other argument is a git source: https://, ssh://, or scp-style git@host:path. \
            A trailing @ref is a ref when the text after the last @ has no / and no :. \
            --ref sets the ref explicitly, including a branch that contains /. Both forms \
            together is an error. --path selects the package directory. The default is the \
            repository root.\n\n\
            Without --trust, a git source is fetched and validated and nothing is written. \
            The result names the commit and the command that installs that commit. Pass \
            --trust only when you mean to install that source. --trust is a plain flag.\n\n\
            The install holds the write lock. It plans types/<name>.toml, \
            types/<name>/skill/**, and types/<name>/package.toml. It writes a missing file, \
            leaves an identical file, and refuses a different file. Any refusal writes nothing.\n\n\
            A declaration that already equals the package file and has no package.toml is \
            adopted. Skill files are written, then the declaration, then package.toml.\n\n\
            A source or ref that starts with - is an error. http://, file://, ext::, git://, \
            and a scheme-less path are errors. A url with a password is an error. --path that \
            is absolute or contains .. is an error.\n\n\
            --json prints the envelope. --vault <dir> selects the vault."
    )]
    Add {
        /// Official type name, or a git source (https://, ssh://, or git@host:path).
        #[arg(value_name = "name-or-git-source", allow_hyphen_values = true)]
        source: String,
        /// Git ref. Use this for a branch name that contains /.
        #[arg(long = "ref", value_name = "ref", allow_hyphen_values = true)]
        git_ref: Option<String>,
        /// Package directory inside the repository. Default is the repository root.
        #[arg(long, value_name = "subdir")]
        path: Option<String>,
        /// Install the git source. Without this flag the command writes nothing.
        #[arg(long)]
        trust: bool,
    },
    /// Refresh one installed type from its recorded source.
    #[command(
        long_about = "Refresh one installed type from the source package.toml records.\n\n\
            The recorded url, path, ref, and official version are not changed. A git ref of \
            40 hex stays that commit and is not fetched, except with --force, which fetches \
            that commit so local edits can be restored. Any other git ref is fetched at \
            depth 1. Official types are read from the embedded package.\n\n\
            A git source needs --trust on every update. Without it nothing is written. \
            --trust on an official type is accepted and has no effect.\n\n\
            A recorded file that differs or is missing, or an unrecorded file under skill/, \
            is LOCAL_EDITS and nothing is written. --force overwrites those edits, rewrites \
            missing files, and removes unrecorded files under skill/. Files the new package \
            dropped are removed when they were recorded and unedited, or with --force.\n\n\
            The pack is checked before any write. A refusal writes nothing. Run mnemic check \
            after an update. --json prints the envelope. --vault <dir> selects the vault."
    )]
    Update {
        /// Installed type name.
        #[arg(value_name = "name")]
        name: String,
        /// Overwrite local edits and remove unrecorded skill files.
        #[arg(long)]
        force: bool,
        /// Accept the git source's new text. Required for every git update.
        #[arg(long)]
        trust: bool,
    },
}
