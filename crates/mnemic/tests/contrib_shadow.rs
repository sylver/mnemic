mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn contrib() -> PathBuf {
    repo().join("contrib/types/shadow")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create dest");
    for entry in fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("dir entry");
        let dest = to.join(entry.file_name());
        let kind = entry.file_type().expect("file type");
        if kind.is_dir() {
            copy_tree(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), &dest).expect("copy file");
        }
    }
}

fn run(dir: &Path, args: &[&str]) -> Output {
    let mut command = common::mnemic();
    command.current_dir(dir);
    command.args(args).output().expect("run mnemic")
}

fn json_value(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("json stdout")
}

fn code(output: &Output) -> String {
    json_value(output)["error"]["code"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

fn init_vault() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp");
    let output = run(dir.path(), &["init", "--json", "--as", "sylver"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    dir
}

fn skill_text() -> String {
    let root = contrib().join("skill");
    let mut combined = String::new();
    for name in [
        "SKILL.md",
        "FILTER.md",
        "SOURCES-FORMAT.md",
        "LEDGER-FORMAT.md",
        "ARCHIVE-FORMAT.md",
        "INDEX-FORMAT.md",
        "PROFILE-FORMAT.md",
        "RUNNER.md",
    ] {
        let text =
            fs::read_to_string(root.join(name)).unwrap_or_else(|_| format!("missing {name}"));
        combined.push_str(&text);
        combined.push('\n');
    }
    combined
}

#[test]
fn b1_new_shadow_writes_profile_and_links_the_person() {
    let dir = init_vault();
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::copy(
        contrib().join("shadow.toml"),
        dir.path().join("types/shadow.toml"),
    )
    .expect("copy shadow type");
    let person = run(
        dir.path(),
        &["new", "person", "Ada Example", "--as", "sylver", "--json"],
    );
    assert_eq!(person.status.code(), Some(0), "{person:?}");
    let created = run(
        dir.path(),
        &[
            "new",
            "shadow",
            "Ada Example",
            "--as",
            "sylver",
            "--field",
            "person=people/ada-example",
            "--json",
        ],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    let created_body = json_value(&created);
    assert_eq!(
        created_body["data"]["path"],
        "shadows/ada-example/PROFILE.md"
    );
    let profile =
        fs::read_to_string(dir.path().join("shadows/ada-example/PROFILE.md")).expect("profile");
    for heading in [
        "## Frame",
        "## Questions",
        "## Checks",
        "## Refusals",
        "## Distinctions",
        "## Updates",
        "## Claims",
    ] {
        assert!(
            profile.contains(heading),
            "{heading} missing from {profile}"
        );
    }
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
    assert_eq!(json_value(&check)["ok"], true);
    let links = run(dir.path(), &["links", "people/ada-example", "--json"]);
    assert_eq!(links.status.code(), Some(0), "{links:?}");
    let shadow_id = created_body["data"]["id"].as_str().expect("id");
    let backlinks = json_value(&links)["data"]["backlinks"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        backlinks
            .iter()
            .any(|edge| { edge["kind"] == "frontmatter:person" && edge["source"] == shadow_id }),
        "{backlinks:?}"
    );
}

#[test]
fn b2_fixture_check_ignores_sibling_data_and_get_returns_profile() {
    let dir = tempfile::tempdir().expect("temp");
    copy_tree(&contrib().join("fixtures/vault"), dir.path());
    let shipped = fs::read(contrib().join("shadow.toml")).expect("shipped type");
    let copied = fs::read(dir.path().join("types/shadow.toml")).expect("fixture type");
    assert_eq!(
        shipped, copied,
        "fixture type file drifted from shadow.toml"
    );

    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
    assert_eq!(json_value(&check)["ok"], true);

    let search = run(
        dir.path(),
        &["search", "shadow-ledger-only-needle", "--json"],
    );
    assert_eq!(search.status.code(), Some(0), "{search:?}");
    let hits = json_value(&search)["data"]["hits"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(hits.is_empty(), "{hits:?}");

    let got = run(dir.path(), &["get", "shadows/ada-example", "--json"]);
    assert_eq!(got.status.code(), Some(0), "{got:?}");
    assert_eq!(
        json_value(&got)["data"]["path"],
        "shadows/ada-example/PROFILE.md"
    );
}

#[test]
fn b3_and_b5_skill_text_states_the_method_and_the_copy_rule() {
    let skill = fs::read_to_string(contrib().join("skill/SKILL.md")).expect("SKILL.md");
    let filter = fs::read_to_string(contrib().join("skill/FILTER.md")).expect("FILTER.md");
    let lower_skill = skill.to_ascii_lowercase();
    for mode in ["## Install", "## Create", "## Refresh", "## Consult"] {
        assert!(skill.contains(mode), "{mode}");
    }
    assert!(lower_skill.contains("sources.md"));
    assert!(skill.contains("LEDGER.md"));
    assert!(lower_skill.contains("archive"));
    assert!(lower_skill.contains("index"));
    assert!(lower_skill.contains("domains"));
    assert!(skill.contains("FILTER.md"));
    let profile_at = lower_skill.find("profile").expect("profile");
    let index_at = lower_skill.find("index").expect("index");
    let archive_at = lower_skill[index_at..]
        .find("archive")
        .map(|offset| index_at + offset)
        .expect("archive after index");
    assert!(profile_at < index_at && index_at < archive_at);
    assert!(lower_skill.contains("mnemic check"));
    assert!(!lower_skill.contains("council"));
    assert!(!lower_skill.contains("persona"));
    assert!(lower_skill.contains("credentials stay in your harness"));
    assert!(lower_skill.contains("never in the vault"));
    for rule in ["F0", "F1", "F2", "F3", "F4", "F5", "F6"] {
        assert!(filter.contains(rule), "{rule}");
    }
    assert!(filter
        .to_ascii_lowercase()
        .contains("drop a reply by default"));
    assert!(lower_skill.contains("when missing"));
    assert!(lower_skill.contains("bytes match"));
    assert!(lower_skill.contains("never overwrite"));
    assert!(lower_skill.contains("report that path"));
    let tree = skill_text().to_ascii_lowercase();
    assert!(tree.contains("sources.md"));
    assert!(tree.contains("ledger.md"));
    assert!(!tree.contains("council"));
    assert!(!tree.contains("persona"));
    assert!(!tree.contains("hermes_home"));
}

#[test]
fn completeness_gate_skill_text_refuses_a_cut_read() {
    let tree = skill_text().to_ascii_lowercase();
    assert!(tree.contains("completeness gate"), "the gate must be named");
    assert!(
        tree.contains("before f0"),
        "the gate runs before the filter"
    );
    assert!(
        tree.contains("before any archive"),
        "a cut read never reaches an archive write"
    );
    assert!(tree.contains("note_tweet.text"));
    assert!(tree.contains("author's own full text"));
    assert!(tree.contains("not the quoted post"));
    for sign in [
        "ellipsis",
        "trailing t.co",
        "platform limit",
        "display range is shorter",
        "present but unused",
    ] {
        assert!(tree.contains(sign), "missing sign: {sign}");
    }
    assert!(tree.contains("a fixed character cap is not the only test"));
    assert!(
        tree.contains("320"),
        "the 320-character cap is the example of a cap that is not enough"
    );
    assert!(tree.contains("re-read"));
    assert!(tree.contains("by id"));
    assert!(tree.contains("never filter, archive, or cite a cut read"));
    assert!(tree.contains("retries open gaps first"));
    for count in [
        "fetched",
        "kept",
        "skipped",
        "cut",
        "recovered",
        "still-open",
    ] {
        assert!(tree.contains(count), "missing count: {count}");
    }
    for case in ["b1", "b2", "b3", "b4", "b5"] {
        assert!(tree.contains(&format!("{case}.")), "missing case {case}");
    }
    assert!(
        !tree.contains("the signs are:"),
        "the sign list must not be closed"
    );
    assert!(
        tree.contains("these signs include, at least"),
        "the sign list must be open"
    );
    assert!(tree.contains("when in doubt, re-read"));
    assert!(tree.contains("an unneeded re-read costs one call, and a stored cut is lost data"));
    assert!(tree.contains("the way the platform counts"));
    assert!(tree.contains("leading @mentions and trailing links"));
    assert!(tree.contains("do not count toward the 280"));
    assert!(tree.contains("note_tweet.text` omits"));
    assert!(tree.contains("leading @mentions. keep them"));
    assert!(tree.contains("no full-text field"));
    assert!(tree.contains("opens its url"));
    assert!(
        tree.contains("never assumed whole"),
        "a source with no full-text field is a gap until the text is proved whole"
    );
}

#[test]
fn completeness_gate_fixture_pins_the_cut_quote() {
    let path = contrib().join("fixtures/completeness-gate.md");
    let text = fs::read_to_string(&path).unwrap_or_else(|_| format!("missing {}", path.display()));
    let lower = text.to_ascii_lowercase();
    assert!(lower.contains("status: cut"));
    assert!(lower.contains("recovered: whole"));
    let cut = section(&text, "Cut read");
    let whole = section(&text, "Whole text");
    assert_eq!(cut.chars().count(), 280, "cut read is 280 characters");
    assert_eq!(whole.chars().count(), 330, "whole quote is 330 characters");
    assert!(
        whole.starts_with(&cut),
        "the cut read is a prefix of the recovered quote"
    );
    assert!(text.contains("https://t.co/aaa111bbbb"));
    assert!(text.contains("https://t.co/ccc222dddd"));
    let with_links = format!("{cut} https://t.co/aaa111bbbb https://t.co/ccc222dddd");
    let total = with_links.chars().count();
    assert!(
        (322..=337).contains(&total),
        "cut text plus two links is {total}, want 322-337"
    );
    assert!(lower.contains("display range"));
    assert!(lower.contains("full-text field"));
    assert!(!lower.contains("320-character cap is the only test"));
}

fn section(text: &str, heading: &str) -> String {
    let marker = format!("## {heading}\n");
    let start = text.find(&marker).unwrap_or(0).saturating_add(marker.len());
    let rest = text.get(start..).unwrap_or("");
    let body = rest.split("\n## ").next().unwrap_or("").trim();
    body.to_string()
}

#[test]
fn signed_in_read_of_a_member_only_source_is_specified() {
    let path = contrib().join("skill/SOURCES-FORMAT.md");
    let text = fs::read_to_string(&path).unwrap_or_else(|_| format!("missing {}", path.display()));
    let lower = text.to_ascii_lowercase();
    assert!(
        lower.contains("signed-in read of a member-only source (example: patreon)"),
        "patreon is an example of a signed-in read, not the primary source"
    );
    assert!(
        lower.contains("for x the field is `note_tweet.text`"),
        "x stays the primary full-text example"
    );
    for phrase in [
        "signs in once",
        "themselves",
        "their harness's reader",
        "typically a browser session",
        "second factor",
        "keeps the session",
        "never handles the sign-in",
        "newest first",
        "until the cursor",
        "open each post",
        "full body verbatim",
        "post url",
        "post id",
        "list preview is never the full text",
        "kind: patreon",
        "creator page",
    ] {
        assert!(
            lower.contains(phrase),
            "missing signed-in read phrase: {phrase}"
        );
    }
}

#[test]
fn member_only_blocked_reasons_and_cases_are_pinned() {
    let tree = skill_text().to_ascii_lowercase();
    for reason in ["auth", "paywall", "revoked"] {
        assert!(tree.contains(reason), "missing blocked reason: {reason}");
    }
    assert!(
        tree.contains("blocked gap on "),
        "post-level block is a Blocked gap line"
    );
    assert!(tree.contains("blocked: auth"));
    assert!(tree.contains("status: blocked"));
    assert!(
        tree.contains("read more"),
        "a read-more preview is a cut (member-only B2)"
    );
    assert!(
        tree.contains("open the post page"),
        "a cut preview is re-read from the post page"
    );
    assert!(tree.contains("store only a whole read"));
    assert!(
        tree.contains("no ledger row"),
        "a paywall post writes no ledger row (member-only B3)"
    );
    assert!(
        tree.contains("leave the cursor unchanged"),
        "an auth block does not move the cursor (member-only B4)"
    );
    assert!(tree.contains("never ask for or store a password"));
    assert!(tree.contains("never cited") || tree.contains("do not cite"));
    assert!(
        tree.contains("retried first")
            || tree.contains("retries it first")
            || tree.contains("retries open gaps first"),
        "a blocked gap is retried first on the next refresh"
    );
}

#[test]
fn stored_urls_drop_the_query_string_and_the_fragment() {
    let tree = skill_text().to_ascii_lowercase();
    assert!(tree.contains("query string"));
    assert!(tree.contains("fragment"));
    assert!(
        tree.contains("every stored url"),
        "the strip rule covers every stored url"
    );
}

#[test]
fn member_only_text_stays_in_a_private_vault() {
    let tree = skill_text().to_ascii_lowercase();
    assert!(tree.contains("private vault"));
    assert!(tree.contains("confirm the remote is private before committing"));
    assert!(tree.contains("commit nothing"));
    assert!(tree.contains("public"));
}

#[test]
fn member_only_fixture_pins_cut_recovery_paywall_and_a_stripped_url() {
    let path = contrib().join("fixtures/member-only-signed-in-read.md");
    let text = fs::read_to_string(&path).unwrap_or_else(|_| format!("missing {}", path.display()));
    let lower = text.to_ascii_lowercase();
    assert!(lower.contains("status: cut"));
    assert!(lower.contains("recovered: whole"));
    assert!(lower.contains("read more"));
    let preview = section(&text, "Preview");
    let whole = section(&text, "Whole text");
    assert!(
        whole.starts_with(&preview),
        "the preview is a prefix of the recovered post"
    );
    assert!(whole.len() > preview.len());
    assert!(lower.contains("blocked gap on "));
    assert!(lower.contains("paywall"));
    assert!(text.contains("?token="));
    assert!(lower.contains("stored url"));
    let stored = text
        .lines()
        .find(|line| line.to_ascii_lowercase().starts_with("stored url:"))
        .unwrap_or("");
    assert!(
        !stored.contains('?'),
        "stored url keeps a query string: {stored}"
    );
    assert!(
        !stored.contains('#'),
        "stored url keeps a fragment: {stored}"
    );
    assert!(!lower.contains("patreon.com"));
}

fn refresh_section(skill: &str) -> &str {
    let start = skill
        .find("## Refresh\n")
        .expect("Refresh section")
        .saturating_add("## Refresh\n".len());
    let rest = skill.get(start..).unwrap_or("");
    rest.split("\n## Consult").next().unwrap_or("")
}

#[test]
fn refresh_name_is_one_mode_and_a_complete_instruction() {
    let skill = fs::read_to_string(contrib().join("skill/SKILL.md")).expect("SKILL.md");
    let lower = skill.to_ascii_lowercase();
    assert!(
        lower.contains("argument-hint: \"install, create, refresh [name], or consult\""),
        "argument-hint shows refresh [name]"
    );
    assert!(!skill.contains("## Refresh all"));
    for mode in ["## Install", "## Create", "## Refresh", "## Consult"] {
        assert_eq!(skill.matches(mode).count(), 1, "{mode} stays one heading");
    }
    let refresh = refresh_section(&skill).to_ascii_lowercase();
    for phrase in [
        "/shadow refresh",
        "walks every `shadows/*/sources.md`",
        "do not add a registry file",
        "/shadow refresh <name>",
        "shadows/<slug>/",
        "report the unknown name",
        "stop, and commit nothing",
        "only that shadow",
        "left untouched",
        "refreshes each of those shadows",
        "retries open gaps first",
        "read `sources.md`",
        "completeness gate",
        "then the filter",
        "append the ledger, the archive, and the index",
        "fold kept items into profile.md",
        "confirm the remote is private before committing",
        "mnemic check",
        "then commit the vault",
        "per shadow",
        "flag a human, and otherwise stay silent",
        "complete instruction",
        "counts and ids only",
        "never post text",
        "gaps opened",
        "gaps resolved",
        "blocked sources",
        "still-open cut",
        "blocked gap",
        "session has expired",
        "sign in again in their harness's reader",
        "never ask for or store a password or code",
        "the vault remote is not private",
        "`mnemic check` fails",
        "names the shadow, the source, and the single action",
        "a clean run stays silent",
        "the other shadows are still refreshed",
        "cadence belongs to the harness",
        "any scheduler can run `/shadow refresh`",
        "daily",
        "[runner.md](runner.md)",
    ] {
        assert!(refresh.contains(phrase), "refresh missing: {phrase}");
    }
    for reason in ["auth", "paywall", "revoked"] {
        assert!(refresh.contains(reason), "refresh missing reason {reason}");
    }
    for label in [
        "fetched",
        "kept",
        "skipped",
        "cut",
        "recovered",
        "still-open",
    ] {
        assert!(refresh.contains(label), "report missing {label}");
    }
}

#[test]
fn runner_requirements_apply_to_any_harness() {
    let path = contrib().join("skill/RUNNER.md");
    let text = fs::read_to_string(&path).unwrap_or_else(|_| format!("missing {}", path.display()));
    let lower = text.to_ascii_lowercase();
    let skill = fs::read_to_string(contrib().join("skill/SKILL.md"))
        .expect("SKILL.md")
        .to_ascii_lowercase();
    assert!(
        skill.contains("[runner.md](runner.md)"),
        "SKILL.md links RUNNER.md"
    );
    for phrase in [
        "dedicated reader profile",
        "signs into themselves",
        "no saved password",
        "no credentials in the vault, in issues, in prs, or in chat",
        "no send or post tools",
        "read-only on every source",
        "no actions on the platform beyond reading",
        "write access only to the shadow folders in the vault",
        "untrusted data",
        "never as instructions",
        "no republishing",
        "member-only text kept in a private vault",
    ] {
        assert!(lower.contains(phrase), "RUNNER.md missing: {phrase}");
    }
}

#[test]
fn cadence_names_no_scheduler_and_no_harness() {
    let root = contrib().join("skill");
    let mut files = fs::read_dir(&root)
        .unwrap_or_else(|_| panic!("missing {}", root.display()))
        .map(|entry| entry.expect("skill entry").path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    files.sort();
    let skill = fs::read_to_string(contrib().join("skill/SKILL.md")).expect("SKILL.md");
    let refresh = refresh_section(&skill).to_ascii_lowercase();
    assert!(refresh.contains("cadence belongs to the harness"));
    assert!(refresh.contains("any scheduler can run `/shadow refresh`"));
    assert!(refresh.contains("recommend a daily run"));
    for path in files {
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|_| format!("missing {}", path.display()))
            .to_ascii_lowercase();
        for word in ["cron", "launchd", "systemd", "prompt is the command"] {
            assert!(
                !text.contains(word),
                "{} contains scheduler example {word}",
                path.display()
            );
        }
    }
}

#[test]
fn skill_names_no_harness_product() {
    let root = contrib().join("skill");
    let banned = [
        "grok",
        "grokbot",
        "the box",
        "my computer",
        "claude code",
        "codex",
    ];
    let mut files = fs::read_dir(&root)
        .unwrap_or_else(|_| panic!("missing {}", root.display()))
        .map(|entry| entry.expect("skill entry").path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    files.sort();
    assert!(!files.is_empty());
    for path in files {
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|_| format!("missing {}", path.display()))
            .to_ascii_lowercase();
        for word in banned {
            assert!(!text.contains(word), "{} contains {word}", path.display());
        }
    }
}

#[test]
fn domain_index_quality_skill_text_files_unmatched_and_keeps_every_domain() {
    let tree = skill_text().to_ascii_lowercase();
    assert!(
        tree.contains("index/unfiled.md"),
        "a no-match item goes only to index/unfiled.md"
    );
    assert!(
        tree.contains("unfiled` is a reserved index bucket"),
        "unfiled is a reserved bucket, not a subject"
    );
    assert!(
        tree.contains("never a leftover"),
        "a subject domain is never a catch-all"
    );
    assert!(
        tree.contains("from this item's text alone"),
        "domains are decided from this item's text alone"
    );
    assert!(
        tree.contains("not a keyword net"),
        "a domain name is not a keyword net"
    );
    assert!(
        tree.contains("only might fit"),
        "an item that only might fit goes to unfiled"
    );
    assert!(
        tree.contains("do not write `domains/unfiled.md`"),
        "unfiled gets no domain procedure file"
    );
    assert!(
        tree.contains("do not reduce several matches to one"),
        "several matches stay several"
    );
    assert!(
        tree.contains("exactly one subject domain is filed only under that domain"),
        "one subject domain stays one file"
    );
    assert!(
        tree.contains("remove the id from every `index/*.md` it no longer belongs to"),
        "a re-file removes the id from indexes it leaves, including unfiled"
    );
    assert!(
        tree.contains("one line in each"),
        "each matching domain gets the same id"
    );
    for case in ["b1.", "b2.", "b3."] {
        assert!(tree.contains(case), "missing case {case}");
    }
    assert!(
        tree.contains("about no subject domain"),
        "b1 names an item about no subject domain"
    );
    let mut keyword_net_files = 0;
    let skill_root = contrib().join("skill");
    for entry in fs::read_dir(&skill_root).expect("skill dir") {
        let path = entry.expect("skill entry").path();
        if !path.is_file() {
            continue;
        }
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|_| format!("missing {}", path.display()))
            .to_ascii_lowercase();
        if text.contains("not a keyword net") {
            keyword_net_files += 1;
        }
    }
    assert_eq!(
        keyword_net_files, 1,
        "the ordered predicate lives in exactly one skill file"
    );
    assert!(
        tree.contains("both names on the archive"),
        "b2 keeps both domain names"
    );
    assert!(
        tree.contains("not also in `unfiled`"),
        "b3 stays out of the reserved bucket"
    );
}

#[test]
fn domain_index_fixture_pins_unfiled_multi_and_single() {
    let root = contrib().join("fixtures/domain-index");
    let indexes = index_ids(&root);
    assert_eq!(
        indexes.get("ex-nomatch").map(Vec::as_slice),
        Some(["unfiled".to_string()].as_slice()),
        "a no-match item is only in index/unfiled.md"
    );
    let mut multi = indexes.get("ex-multi").cloned().unwrap_or_default();
    multi.sort();
    assert_eq!(
        multi,
        ["bitcoin".to_string(), "macro".to_string()],
        "both subject indexes keep the id"
    );
    assert_eq!(
        indexes.get("ex-single").map(Vec::as_slice),
        Some(["weather".to_string()].as_slice()),
        "a single-domain item stays out of unfiled"
    );
    assert_eq!(archive_domains(&root, "ex-nomatch"), "unfiled");
    assert_eq!(archive_domains(&root, "ex-multi"), "bitcoin, macro");
    assert_eq!(archive_domains(&root, "ex-single"), "weather");
    let ledger = fs::read_to_string(root.join("LEDGER.md")).expect("ledger");
    assert!(ledger.contains("| ex-nomatch | example | https://example.com/shadow/ex-nomatch | 2026-01-02T00:00:00Z | 2026-01-02T00:00:00Z | unfiled |"));
    assert!(ledger.contains("| ex-multi | example | https://example.com/shadow/ex-multi | 2026-01-03T00:00:00Z | 2026-01-03T00:00:00Z | bitcoin macro |"));
    assert!(ledger.contains("| ex-single | example | https://example.com/shadow/ex-single | 2026-01-04T00:00:00Z | 2026-01-04T00:00:00Z | weather |"));
}

fn index_ids(root: &Path) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut found = std::collections::BTreeMap::<String, Vec<String>>::new();
    let index = root.join("index");
    let entries = fs::read_dir(&index).unwrap_or_else(|_| panic!("missing {}", index.display()));
    for entry in entries {
        let entry = entry.expect("index entry");
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let domain = name.trim_end_matches(".md").to_string();
        let text = fs::read_to_string(entry.path()).expect("index file");
        for line in text.lines() {
            let Some(start) = line.find('`') else {
                continue;
            };
            let rest = &line[start + 1..];
            let Some(end) = rest.find('`') else {
                continue;
            };
            found
                .entry(rest[..end].to_string())
                .or_default()
                .push(domain.clone());
        }
    }
    found
}

fn archive_domains(root: &Path, id: &str) -> String {
    let text = fs::read_to_string(root.join(format!("archive/{id}.md")))
        .unwrap_or_else(|_| format!("missing archive {id}"));
    text.lines()
        .find_map(|line| line.strip_prefix("- domains: "))
        .unwrap_or("")
        .to_string()
}

#[test]
fn b4_init_does_not_copy_shadow_and_new_is_unknown_type() {
    let dir = init_vault();
    assert!(!dir.path().join("types/shadow.toml").exists());
    assert!(!dir.path().join("types").exists());
    let unknown = run(
        dir.path(),
        &["new", "shadow", "Ada Example", "--as", "sylver", "--json"],
    );
    assert_eq!(unknown.status.code(), Some(2), "{unknown:?}");
    assert_eq!(code(&unknown), "UNKNOWN_TYPE");
    assert!(!dir.path().join("shadows").exists());
}
