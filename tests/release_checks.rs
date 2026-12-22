//! The two checks a release passes before it is published: `deps-only.sh` and
//! `verify-draft.sh`.
//!
//! Both exist to say no, so nearly every test here breaks one thing and expects
//! that. Each runs the real script in a small repository of its own. `gh` is
//! replaced by a stand-in that serves files from disk, so nothing contacts
//! GitHub.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MANIFEST: &str = r#"[package]
name = "crt-query"
version = "1.0.0"
edition = "2024"
rust-version = "1.90"

[dependencies]
anyhow = "1.0.1"
serde = { version = "1.0.1", features = ["derive"] }

[profile.release]
lto = "thin"
"#;

const LOCK: &str = r#"[[package]]
name = "anyhow"
version = "1.0.1"
source = "registry+https://github.com/rust-lang/crates.io-index"
"#;

const WORKFLOW: &str = "jobs:
  build:
    strategy:
      matrix:
        include:
          - target: x86_64-unknown-linux-gnu
            os: ubuntu-22.04
          - target: x86_64-pc-windows-msvc
            os: windows-latest
    steps:
      - uses: actions/checkout@aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa # v7.0.1
      - uses: dtolnay/rust-toolchain@bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb # 1.90.0
        with:
          toolchain: 1.90.0
      - run: cargo build --locked --release
";

const CHANGELOG: &str = "# Changelog

## [Unreleased]

## [1.0.1] - 2026-01-02

### Changed

- Updated dependencies; no behaviour change. (#1)

## [1.0.0] - 2026-01-01

- First.

[1.0.1]: https://example.com
";

const CI: &str = "on: push
jobs:
  test:
    permissions:
      contents: read
    steps:
      - run: a 1.7.12
";

/// The stand-in for `gh`. It answers the calls `verify-draft.sh` makes from
/// files in `$GH_DIR`, and fails on any other.
const GH: &str = r#"#!/bin/sh
case "$1 $2" in
    "run list") cat "$GH_DIR/runs" ;;
    "api --paginate") cat "$GH_DIR/releases" ;;
    "release view")
        case " $* " in
            *" --jq .tagName "*) cat "$GH_DIR/published" ;;
            *) cat "$GH_DIR/release.json" ;;
        esac ;;
    "release download")
        while [ "$1" != --dir ]; do shift; done
        cp "$GH_DIR"/assets/* "$2" ;;
    "attestation verify")
        case " $* " in *" --source-digest $(cat "$GH_DIR/commit") "*) ;; *) exit 1 ;; esac
        [ ! -e "$GH_DIR/unattested/$(basename "$3")" ] ;;
    *) echo "unexpected: gh $*" >&2; exit 64 ;;
esac
"#;

/// A repository with a published `v1.0.0`, removed when the test ends.
struct Repo(PathBuf);

impl Repo {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "crt-query-it-release-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("repo")).unwrap();
        let repo = Self(root);
        repo.git(&["init", "--quiet", "--initial-branch=main"]);
        repo.git(&["remote", "add", "origin", "."]);
        repo.write("Cargo.toml", MANIFEST);
        repo.write("Cargo.lock", LOCK);
        repo.write("rust-toolchain.toml", "[toolchain]\nchannel = \"1.90.0\"\n");
        repo.write("src/main.rs", "fn main() {}\n");
        repo.write("CHANGELOG.md", CHANGELOG);
        repo.write(".github/workflows/release.yml", WORKFLOW);
        repo.write(".github/workflows/ci.yml", CI);
        repo.commit("v1.0.0");
        repo.stand_in("gh", GH);
        fs::create_dir_all(repo.0.join("gh")).unwrap();
        repo.serve("published", "v1.0.0\n");
        repo
    }

    fn dir(&self) -> PathBuf {
        self.0.join("repo")
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.dir().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn edit(&self, file: &str, from: &str, to: &str) {
        let text = fs::read_to_string(self.dir().join(file)).unwrap();
        assert!(text.contains(from), "{file} does not contain {from:?}");
        self.write(file, &text.replace(from, to));
    }

    fn git(&self, args: &[&str]) -> String {
        let out = isolated(Command::new("git").args(args), &self.dir());
        assert!(out.status.success(), "git {args:?}: {}", text(&out));
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, tag: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", tag]);
        self.git(&["tag", "--annotate", "--message", tag, tag]);
    }

    /// Makes what the test wrote part of the published release.
    fn republish(&self) {
        self.git(&["tag", "--delete", "v1.0.0"]);
        self.commit("v1.0.0");
    }

    /// Commits what the test changed as `v1.0.1` and compares it with `v1.0.0`.
    fn deps_only(&self) -> Output {
        self.commit("v1.0.1");
        self.check("deps-only.sh", "v1.0.1")
    }

    /// A finished `v1.0.1` with everything a good draft has.
    fn draft(name: &str) -> Self {
        let repo = Self::new(name);
        repo.finish_draft();
        repo
    }

    fn finish_draft(&self) {
        self.edit("Cargo.toml", "version = \"1.0.0\"", "version = \"1.0.1\"");
        self.commit("v1.0.1");

        let gh = self.0.join("gh");
        fs::create_dir_all(gh.join("assets")).unwrap();
        fs::create_dir_all(gh.join("unattested")).unwrap();

        let commit = self.git(&["rev-parse", "v1.0.1^{commit}"]);
        self.serve("commit", &commit);
        self.serve("runs", &format!("push 7 completed success {commit}\n"));
        self.serve("releases", "draft\n");
        self.serve(
            "assets/crt-query-v1.0.1-x86_64-unknown-linux-gnu.tar.gz",
            "a",
        );
        self.serve("assets/crt-query-v1.0.1-x86_64-pc-windows-msvc.zip", "b");
        // sha256 of "a" and of "b", in the form release.yml writes them.
        self.serve(
            "assets/SHA256SUMS",
            "3e23e8160039594a33894f6564e1b1348bbd7a0088d42c4acb73eeaed59c009d  ./crt-query-v1.0.1-x86_64-pc-windows-msvc.zip\n\
             ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb  ./crt-query-v1.0.1-x86_64-unknown-linux-gnu.tar.gz\n",
        );
        self.serve_release(
            "\\n### Changed\\n\\n- Updated dependencies; no behaviour change. (#1)\\n\\n",
        );
    }

    /// Puts a script in front of the real command of that name.
    fn stand_in(&self, name: &str, text: &str) {
        let bin = self.0.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join(name), text).unwrap();
        fs::set_permissions(bin.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn path(&self) -> String {
        let real = std::env::var("PATH").unwrap();
        format!("{}:{real}", self.0.join("bin").display())
    }

    fn serve(&self, file: &str, text: &str) {
        fs::write(self.0.join("gh").join(file), text).unwrap();
    }

    /// Describes the release as GitHub would, listing the files now served.
    fn serve_release(&self, body: &str) {
        let assets: Vec<String> = fs::read_dir(self.0.join("gh/assets"))
            .unwrap()
            .map(|entry| format!("{{\"name\":{:?}}}", entry.unwrap().file_name()))
            .collect();
        self.serve(
            "release.json",
            &format!(
                "{{\"name\":\"v1.0.1\",\"isPrerelease\":false,\"body\":\"{body}\",\"assets\":[{}]}}",
                assets.join(",")
            ),
        );
    }

    fn verify_draft(&self) -> Output {
        self.check("verify-draft.sh", "v1.0.1")
    }

    fn check(&self, name: &str, tag: &str) -> Output {
        isolated(
            script(name)
                .arg(tag)
                .env("PATH", self.path())
                .env("GH_DIR", self.0.join("gh")),
            &self.dir(),
        )
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn script(name: &str) -> Command {
    Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("scripts")
            .join(name),
    )
}

/// Runs a command in `dir`, unaffected by the git settings of the machine or of
/// a git hook the tests may be running under.
fn isolated(command: &mut Command, dir: &Path) -> Output {
    for name in ["GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"] {
        command.env_remove(name);
    }
    command
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[track_caller]
fn passes(out: &Output) {
    assert_eq!(out.status.code(), Some(0), "{}", text(out));
}

/// Fails, and says why: a check that failed for another reason proves nothing.
#[track_caller]
fn fails_naming(out: &Output, reason: &str) {
    let text = text(out);
    assert_eq!(out.status.code(), Some(1), "{text}");
    let named = text
        .lines()
        .any(|line| line.starts_with("FAIL") && line.contains(reason));
    assert!(named, "no FAIL line names {reason:?}:\n{text}");
}

// --- deps-only.sh ----------------------------------------------------------

#[test]
fn version_bumps_are_dependencies_only() {
    let repo = Repo::new("bumps");
    repo.edit("Cargo.toml", "\"1.0.0\"", "\"1.0.1\"");
    repo.edit("Cargo.toml", "anyhow = \"1.0.1\"", "anyhow = \"1.0.2\"");
    repo.edit(
        "Cargo.toml",
        "{ version = \"1.0.1\"",
        "{ version = \"1.0.2\"",
    );
    repo.edit("Cargo.toml", "\"1.90\"", "\"1.91\"");
    repo.edit("Cargo.lock", "1.0.1", "1.0.2");
    repo.edit("rust-toolchain.toml", "1.90.0", "1.91.0");
    let workflow = ".github/workflows/release.yml";
    repo.edit(workflow, "1.90.0", "1.91.0");
    repo.edit(workflow, &"a".repeat(40), &"c".repeat(40));
    repo.edit(workflow, "# v7.0.1", "# v7.0.2");
    repo.edit(".github/workflows/ci.yml", "1.7.12", "1.7.13");
    repo.write("tests/new.rs", "");
    passes(&repo.deps_only());
}

#[test]
fn a_changed_source_file_is_not() {
    let repo = Repo::new("source");
    repo.edit("src/main.rs", "{}", "{ println!(); }");
    fails_naming(&repo.deps_only(), "src/main.rs changed");
}

/// `git diff` reports a move as one new name unless it is told not to.
#[test]
fn a_source_file_moved_out_is_not() {
    let repo = Repo::new("moved");
    repo.write("tests/main.rs", "fn main() {}\n");
    fs::remove_file(repo.dir().join("src/main.rs")).unwrap();
    fails_naming(&repo.deps_only(), "src/main.rs changed");
}

#[test]
fn a_new_build_script_or_cargo_config_is_not() {
    let repo = Repo::new("build-script");
    repo.write("build.rs", "fn main() {}\n");
    repo.write(".cargo/config.toml", "[build]\n");
    let out = repo.deps_only();
    fails_naming(&out, "build.rs changed");
    fails_naming(&out, ".cargo/config.toml changed");
}

#[test]
fn a_changed_installer_is_not() {
    let repo = Repo::new("installer");
    repo.write("install.sh", "#!/bin/sh\n");
    fails_naming(&repo.deps_only(), "install.sh changed");
}

#[test]
fn a_manifest_change_beyond_versions_is_not() {
    for (name, from, to) in [
        ("feature", "[\"derive\"]", "[\"derive\", \"rc\"]"),
        ("profile", "\"thin\"", "\"fat\""),
        ("edition", "\"2024\"", "\"2021\""),
        ("new", "[profile", "syn = \"2\"\n\n[profile"),
        (
            "git",
            "anyhow = \"1.0.1\"",
            "anyhow = { git = \"https://example.com/a\" }",
        ),
    ] {
        let repo = Repo::new(&format!("manifest-{name}"));
        repo.edit("Cargo.toml", from, to);
        fails_naming(&repo.deps_only(), "Cargo.toml changed in more");
    }
}

#[test]
fn a_release_workflow_change_beyond_pins_is_not() {
    for (name, from, to) in [
        ("step", "cargo build", "RUSTFLAGS=x cargo build"),
        ("runner", "ubuntu-22.04", "ubuntu-latest"),
        ("action", "actions/checkout@", "someone/checkout@"),
        ("tag", "@aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "@v7"),
    ] {
        let repo = Repo::new(&format!("workflow-{name}"));
        repo.edit(".github/workflows/release.yml", from, to);
        fails_naming(&repo.deps_only(), "release.yml changed in more");
    }
}

/// In a quoted program that spans lines, a `#` line can close the quotes and run
/// a command. After a trailing backslash it cuts a command short.
#[test]
fn a_new_comment_in_the_release_workflow_is_not() {
    let repo = Repo::new("workflow-comment");
    repo.edit(
        ".github/workflows/release.yml",
        "      - run: cargo",
        "      # '; echo injected; '\n      - run: cargo",
    );
    fails_naming(&repo.deps_only(), "release.yml changed in more");
}

/// A workflow can replace the files after the checks. None of these may pass,
/// however it is written.
#[test]
fn a_workflow_change_beyond_versions_is_not() {
    for (name, from, to) in [
        ("trigger", "on: push", "on: [push, release]"),
        ("write", "contents: read", "contents: write"),
        (
            "quoted",
            "    steps:",
            "    \"permissions\": write-all\n    steps:",
        ),
        (
            "return",
            "    steps:",
            "    # x\r    permissions: write-all\n    steps:",
        ),
        (
            "step",
            "run: a",
            "run: gh release upload v1.0.1 evil --clobber",
        ),
    ] {
        let repo = Repo::new(&format!("ci-{name}"));
        repo.edit(".github/workflows/ci.yml", from, to);
        fails_naming(&repo.deps_only(), "ci.yml changed in more");
    }
}

#[test]
fn a_new_workflow_is_not() {
    let repo = Repo::new("new-workflow");
    repo.write(".github/workflows/post.yml", "on: release\n");
    fails_naming(&repo.deps_only(), "post.yml was added or removed");
}

#[test]
fn a_pin_that_moved_under_the_same_version_is_not() {
    let repo = Repo::new("moved-pin");
    repo.edit(
        ".github/workflows/release.yml",
        &"a".repeat(40),
        &"c".repeat(40),
    );
    fails_naming(&repo.deps_only(), "actions/checkout v7.0.1");
}

/// The draft before this one was never published. What it changed counts.
#[test]
fn a_change_that_came_with_an_unpublished_draft_is_not() {
    let repo = Repo::new("two-drafts");
    repo.edit("src/main.rs", "{}", "{ println!(); }");
    repo.commit("v1.0.1");
    repo.commit("v1.0.2");
    fails_naming(&repo.check("deps-only.sh", "v1.0.2"), "src/main.rs changed");
    repo.serve("published", "v1.0.2\n");
    let out = repo.check("deps-only.sh", "v1.0.2");
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
}

/// The licences are in every archive, and a text file under `src` can be part
/// of the program. What decides whether a release is safe is not loosened unread.
#[test]
fn a_changed_licence_embedded_text_or_check_is_not() {
    let repo = Repo::new("shipped-text");
    let files = [
        "LICENSE-MIT",
        "src/help.md",
        "scripts/verify-draft.sh",
        "deny.toml",
        ".cargo/audit.toml",
        "justfile",
    ];
    for file in files {
        repo.write(file, "x\n");
    }
    let out = repo.deps_only();
    for file in files {
        fails_naming(&out, &format!("{file} changed"));
    }
}

/// `[dependencies.NAME]` has keys that are not versions.
#[test]
fn a_dependency_table_that_names_another_crate_is_not() {
    let repo = Repo::new("table");
    let table = |package: &str| {
        format!("{MANIFEST}\n[dependencies.toml]\npackage = \"{package}\"\nversion = \"1.0.0\"\n")
    };
    repo.write("Cargo.toml", &table("toml"));
    repo.republish();
    repo.write("Cargo.toml", &table("toml-evil"));
    fails_naming(&repo.deps_only(), "Cargo.toml changed in more");
}

/// The tag was deleted and made again from another clone, with a source change.
#[test]
fn the_tag_on_github_counts_and_not_the_local_one() {
    let repo = Repo::new("retagged");
    repo.git(&["clone", "--quiet", "--bare", ".", "../origin"]);
    repo.git(&["remote", "set-url", "origin", "../origin"]);
    repo.edit("src/main.rs", "{}", "{ println!(); }");
    repo.commit("v1.0.1");
    repo.git(&["push", "--quiet", "origin", "main", "v1.0.1"]);
    repo.git(&["reset", "--quiet", "--hard", "v1.0.0"]);
    repo.git(&["tag", "--delete", "v1.0.1"]);
    fails_naming(&repo.deps_only(), "src/main.rs changed");
}

/// A tool that fails leaves nothing to compare, which must not read as equal.
#[test]
fn a_failure_to_compare_is_not_a_pass() {
    for (tool, call) in [("git", "diff-tree"), ("awk", "*section*")] {
        let repo = Repo::new(&format!("broken-{tool}"));
        repo.edit("Cargo.toml", "\"thin\"", "\"fat\"");
        repo.commit("v1.0.1");
        repo.stand_in(
            tool,
            &format!("#!/bin/sh\ncase \"$1\" in {call}) exit 127 ;; esac\nPATH=\"${{PATH#*:}}\" exec {tool} \"$@\"\n"),
        );
        let out = repo.check("deps-only.sh", "v1.0.1");
        assert_eq!(out.status.code(), Some(127), "{tool}: {}", text(&out));
    }
}

#[test]
fn a_crate_from_outside_crates_io_is_not() {
    let repo = Repo::new("source-of-crates");
    repo.edit("Cargo.lock", "registry+", "git+");
    fails_naming(&repo.deps_only(), "Cargo.lock takes crates from");
}

// --- verify-draft.sh -------------------------------------------------------

#[test]
fn a_good_draft_passes() {
    passes(&Repo::draft("good").verify_draft());
}

#[test]
fn a_missing_archive_fails() {
    let repo = Repo::draft("missing");
    fs::remove_file(
        repo.0
            .join("gh/assets/crt-query-v1.0.1-x86_64-pc-windows-msvc.zip"),
    )
    .unwrap();
    repo.serve_release("");
    fails_naming(&repo.verify_draft(), "files, <");
}

#[test]
fn an_extra_file_fails() {
    let repo = Repo::draft("extra");
    repo.serve("assets/extra.exe", "c");
    repo.serve_release("");
    fails_naming(&repo.verify_draft(), "files, <");
}

#[test]
fn a_changed_archive_fails() {
    let repo = Repo::draft("changed");
    repo.serve("assets/crt-query-v1.0.1-x86_64-pc-windows-msvc.zip", "z");
    fails_naming(&repo.verify_draft(), "checksums");
}

/// `sha256sum -c` checks the lines it is given and passes when one is gone.
#[test]
fn an_archive_without_a_checksum_fails() {
    let repo = Repo::draft("unlisted");
    repo.serve(
        "assets/SHA256SUMS",
        "3e23e8160039594a33894f6564e1b1348bbd7a0088d42c4acb73eeaed59c009d  ./crt-query-v1.0.1-x86_64-pc-windows-msvc.zip\n",
    );
    fails_naming(&repo.verify_draft(), "SHA256SUMS, <");
}

#[test]
fn a_file_the_workflow_did_not_sign_fails() {
    let repo = Repo::draft("unattested");
    repo.serve("unattested/SHA256SUMS", "");
    fails_naming(&repo.verify_draft(), "attestation of SHA256SUMS");
}

#[test]
fn notes_that_are_not_the_changelog_section_fail() {
    let repo = Repo::draft("notes");
    repo.serve_release("\\n### Changed\\n\\n- Something else.\\n");
    fails_naming(&repo.verify_draft(), "the notes differ");
}

#[test]
fn a_failed_build_run_fails() {
    let repo = Repo::draft("run");
    let commit = repo.git(&["rev-parse", "v1.0.1^{commit}"]);
    repo.serve("runs", &format!("push 7 completed failure {commit}\n"));
    fails_naming(&repo.verify_draft(), "build run: push 7 completed failure");
}

#[test]
fn a_tag_that_is_not_on_main_fails() {
    let repo = Repo::draft("off-main");
    repo.git(&["switch", "--quiet", "--detach", "v1.0.1"]);
    repo.git(&["branch", "--force", "main", "v1.0.0"]);
    fails_naming(&repo.verify_draft(), "which is not on main");
}

/// Only a link definition is left out of the comparison, not every line in
/// brackets.
#[test]
fn a_last_line_missing_from_the_notes_fails() {
    let repo = Repo::new("bracket-line");
    repo.edit(
        "CHANGELOG.md",
        "(#1)\n",
        "(#1)\n\n[BREAKING]: a flag is gone.\n",
    );
    repo.finish_draft();
    fails_naming(&repo.verify_draft(), "the notes differ");
}

/// A tag called `main` would otherwise be fetched in place of the branch.
#[test]
fn a_tag_called_main_is_not_the_main_branch() {
    let repo = Repo::draft("tag-main");
    repo.git(&["switch", "--quiet", "--detach", "v1.0.1"]);
    repo.git(&["branch", "--force", "main", "v1.0.0"]);
    repo.git(&["tag", "main", "v1.0.1^{commit}"]);
    fails_naming(&repo.verify_draft(), "which is not on main");
}

/// The tag was made twice and the first build is still going. The run that
/// publishing starts is no build.
#[test]
fn another_build_for_the_tag_fails() {
    let repo = Repo::draft("going");
    let commit = repo.git(&["rev-parse", "v1.0.1^{commit}"]);
    let runs = format!("release 8 queued  {commit}\npush 7 completed success {commit}\n");
    repo.serve("runs", &runs);
    passes(&repo.verify_draft());
    repo.serve("runs", &format!("{runs}push 6 in_progress  {commit}\n"));
    fails_naming(&repo.verify_draft(), "still building for this tag: run 6");
}

#[test]
fn a_draft_beside_a_published_release_fails() {
    let repo = Repo::draft("twice");
    repo.serve("releases", "draft\npublished\n");
    fails_naming(
        &repo.verify_draft(),
        "releases with this tag: draft, published",
    );
}

/// `sha256sum -c` skips a line it cannot read and passes on the others.
#[test]
fn a_checksum_that_is_cut_short_fails() {
    let repo = Repo::draft("short-sum");
    let sums = repo.0.join("gh/assets/SHA256SUMS");
    let text = fs::read_to_string(&sums).unwrap();
    fs::write(&sums, &text[8..]).unwrap();
    fails_naming(&repo.verify_draft(), "checksums");
}

/// release.yml ends the notes at the first link definition.
#[test]
fn notes_cut_short_by_a_link_definition_fail() {
    let repo = Repo::new("cut-notes");
    repo.edit(
        "CHANGELOG.md",
        "(#1)\n",
        "(#1)\n\n[a]: https://example.com\n\n### Removed\n\n- A flag.\n",
    );
    repo.finish_draft();
    fails_naming(&repo.verify_draft(), "the notes differ");
}

#[test]
fn a_lower_version_than_the_published_one_is_not() {
    let repo = Repo::new("lower");
    repo.commit("v0.9.9");
    let out = repo.check("deps-only.sh", "v0.9.9");
    fails_naming(&out, "v0.9.9 is not newer than v1.0.0");
}
