# crt-query

> Query [crt.sh](https://crt.sh) certificate-transparency data straight from its
> public PostgreSQL database — no HTTP API, no scraping, no API key.

[![CI](https://github.com/tiredithumans/crt-query/actions/workflows/ci.yml/badge.svg)](https://github.com/tiredithumans/crt-query/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![Rust](https://img.shields.io/badge/rust-1.100.1-orange.svg)](./rust-toolchain.toml)

Three questions from the command line: what certificates exist for a name, what
is inside one certificate, and what is about to expire. Output is a table, JSON,
or CSV.

**What certificates exist for a name.** One row per certificate, newest first,
with every identity the search matched:

```console
$ crt-query search example.com --skip-expired --limit 10
┌─────────────┬──────────────┬────────────────────┬────────────────────┬──────────────────┬────────────────────────────────────┬──────────────────┬──────────────────┐
│ crt.sh ID   ┆ Issuer CA ID ┆ Issuer             ┆ Matched Identities ┆ Common Name      ┆ Serial                             ┆ Not Before (UTC) ┆ Not After (UTC)  │
╞═════════════╪══════════════╪════════════════════╪════════════════════╪══════════════════╪════════════════════════════════════╪══════════════════╪══════════════════╡
│ 22648245559 ┆ 204411       ┆ C=GB, O=Sectigo    ┆ example.com,       ┆ example.com      ┆ 0f8f7abde735d78baa0bd4053f39021c   ┆ 2025-11-21 00:00 ┆ 2026-11-21 23:59 │
│             ┆              ┆ Limited,           ┆ www.example.com    ┆                  ┆                                    ┆                  ┆                  │
│             ┆              ┆ CN=Sectigo Public  ┆                    ┆                  ┆                                    ┆                  ┆                  │
│             ┆              ┆ Server             ┆                    ┆                  ┆                                    ┆                  ┆                  │
│             ┆              ┆ Authentication CA  ┆                    ┆                  ┆                                    ┆                  ┆                  │
│             ┆              ┆ OV R36             ┆                    ┆                  ┆                                    ┆                  ┆                  │
│ 22625564176 ┆ 204411       ┆ C=GB, O=Sectigo    ┆ example.com        ┆ example.com      ┆ 009de10580fa26441939f38af4afb1cb40 ┆ 2025-11-20 00:00 ┆ 2026-11-20 23:59 │
│             ┆              ┆ Limited,           ┆                    ┆                  ┆                                    ┆                  ┆                  │
│             ┆              ┆ CN=Sectigo Public  ┆                    ┆                  ┆                                    ┆                  ┆                  │
│             ┆              ┆ Server             ┆                    ┆                  ┆                                    ┆                  ┆                  │
│             ┆              ┆ Authentication CA  ┆                    ┆                  ┆                                    ┆                  ┆                  │
│             ┆              ┆ OV R36             ┆                    ┆                  ┆                                    ┆                  ┆                  │
└─────────────┴──────────────┴────────────────────┴────────────────────┴──────────────────┴────────────────────────────────────┴──────────────────┴──────────────────┘
```

**What is inside one certificate.** Everything crt.sh holds for one ID, SANs
included. The SHA-256 fingerprint works in place of the ID, bare or
colon-separated as `openssl x509 -fingerprint -sha256` prints it:

```console
$ crt-query cert 22625564176
┌─────────────────────┬────────────────────────────────────────────────────────────────┐
│ crt.sh ID           ┆ 22625564176                                                    │
│ Issuer CA ID        ┆ 204411                                                         │
│ Issuer              ┆ C=GB, O=Sectigo Limited, CN=Sectigo Public Server              │
│                     ┆ Authentication CA OV R36                                       │
│ Subject             ┆ C=US, ST=California, O=Internet Corporation For Assigned Names │
│                     ┆ and Numbers, CN=example.com                                    │
│ Common Name         ┆ example.com                                                    │
│ Serial              ┆ 009de10580fa26441939f38af4afb1cb40                             │
│ Not Before (UTC)    ┆ 2025-11-20 00:00                                               │
│ Not After (UTC)     ┆ 2026-11-20 23:59                                               │
│ SHA-256 Fingerprint ┆ 5c83f01af4edf38533f0da804bb740960120e9da1129216281a8542aea374b │
│                     ┆ dd                                                             │
│ SANs                ┆ example.com; example.edu; example.net; example.org             │
└─────────────────────┴────────────────────────────────────────────────────────────────┘
```

**What is about to expire.** Soonest first, with anything that already expired
in the last 30 days kept in view:

```console
$ crt-query expiring example.com --within 60
┌─────────────┬──────────────┬────────────────────┬────────────────────┬──────────────────┬──────────────────────────────────┬──────────────────┬──────────────────┬───────────┬────────────────┐
│ crt.sh ID   ┆ Issuer CA ID ┆ Issuer             ┆ Matched Identities ┆ Common Name      ┆ Serial                           ┆ Not Before (UTC) ┆ Not After (UTC)  ┆ Days Left ┆ Status         │
╞═════════════╪══════════════╪════════════════════╪════════════════════╪══════════════════╪══════════════════════════════════╪══════════════════╪══════════════════╪═══════════╪════════════════╡
│ 26786991078 ┆ 413864       ┆ C=US, O=SSL        ┆ *.example.com,     ┆ example.com      ┆ 27fd65644d90aa4763b6cfb53d6dcca3 ┆ 2026-05-31 21:39 ┆ 2026-08-29 21:41 ┆ -6        ┆ EXPIRED        │
│             ┆              ┆ Corporation,       ┆ example.com        ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ CN=Cloudflare TLS  ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ Issuing RSA CA 3   ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│ 26786991824 ┆ 413868       ┆ C=US, O=SSL        ┆ *.example.com,     ┆ example.com      ┆ 1aa73fea257be3334b9a29552e6f878e ┆ 2026-05-31 21:39 ┆ 2026-08-29 21:41 ┆ -6        ┆ EXPIRED        │
│             ┆              ┆ Corporation,       ┆ example.com        ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ CN=Cloudflare TLS  ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ Issuing ECC CA 3   ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│ 28361593297 ┆ 413864       ┆ C=US, O=SSL        ┆ *.example.com,     ┆ example.com      ┆ 49c9a73c64f9bda07dd9d469432b505f ┆ 2026-07-29 21:52 ┆ 2026-10-27 22:00 ┆ 53        ┆ EXPIRES IN 53d │
│             ┆              ┆ Corporation,       ┆ example.com        ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ CN=Cloudflare TLS  ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ Issuing RSA CA 3   ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│ 28361594355 ┆ 413868       ┆ C=US, O=SSL        ┆ *.example.com,     ┆ example.com      ┆ 33f0f429d5622a91a1c3d5b6729e11e5 ┆ 2026-07-29 21:52 ┆ 2026-10-27 22:00 ┆ 53        ┆ EXPIRES IN 53d │
│             ┆              ┆ Corporation,       ┆ example.com        ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ CN=Cloudflare TLS  ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ Issuing ECC CA 3   ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│ 28361938121 ┆ 413864       ┆ C=US, O=SSL        ┆ *.example.com,     ┆ example.com      ┆ 62546d11b12882adbce18f65f9372286 ┆ 2026-07-29 22:09 ┆ 2026-10-27 22:17 ┆ 53        ┆ EXPIRES IN 53d │
│             ┆              ┆ Corporation,       ┆ example.com        ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ CN=Cloudflare TLS  ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ Issuing RSA CA 3   ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│ 28361964045 ┆ 413868       ┆ C=US, O=SSL        ┆ *.example.com,     ┆ example.com      ┆ 0624d0ab311558780b7d5213b9631831 ┆ 2026-07-29 22:10 ┆ 2026-10-27 22:17 ┆ 53        ┆ EXPIRES IN 53d │
│             ┆              ┆ Corporation,       ┆ example.com        ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ CN=Cloudflare TLS  ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
│             ┆              ┆ Issuing ECC CA 3   ┆                    ┆                  ┆                                  ┆                  ┆                  ┆           ┆                │
└─────────────┴──────────────┴────────────────────┴────────────────────┴──────────────────┴──────────────────────────────────┴──────────────────┴──────────────────┴───────────┴────────────────┘
```

## Install

| Platform | Command |
| --- | --- |
| macOS · Linux (x86-64 · ARM64) | `brew install tiredithumans/tap/crt-query` |
| macOS · Linux | `curl -fsSL https://raw.githubusercontent.com/tiredithumans/crt-query/main/install.sh \| sh` |
| Windows (x86-64 · ARM64) | `irm https://raw.githubusercontent.com/tiredithumans/crt-query/main/install.ps1 \| iex` |
| From source | `cargo install --locked --git https://github.com/tiredithumans/crt-query` |

Every prebuilt route resolves the newest release, verifies the archive against
that release's `SHA256SUMS`, and stages the new binary beside the installed one
so it only replaces it once it has been shown to run. **Re-run the same command
to upgrade.**

Linux has two prebuilt flavours. The glibc build needs **glibc 2.34 or newer**
— RHEL/Rocky 9, Ubuntu 22.04, Debian 12, Amazon Linux 2023 and anything later.
The musl build is statically linked and needs nothing from the system, so it
runs on Alpine and other musl distributions, and on a glibc older than 2.34.
`install.sh` checks which one the machine needs and says which it chose;
Homebrew installs the glibc build.

<details>
<summary>Script options, and installing by hand</summary>

Piping a script into a shell is a decision, not a default. To read it first:

```sh
curl -fsSL https://raw.githubusercontent.com/tiredithumans/crt-query/main/install.sh -o install.sh
less install.sh
sh install.sh
```

`install.sh` takes `--dir <path>` and `--version vX.Y.Z`. When piping, options
go after `sh -s --`:

```sh
curl -fsSL .../install.sh | sh -s -- --dir "$HOME/.local/bin"
```

`install.sh` also reads `CRT_QUERY_DIR` and `CRT_QUERY_VERSION`, which is the
ergonomic way to configure the piped form — no `sh -s --` needed.

`install.ps1` takes `-Dir <path>`, `-Version vX.Y.Z` and `-NoPathUpdate`. It has
no environment-variable equivalent. It
installs to `%LOCALAPPDATA%\Programs\crt-query` and adds that to your user
`PATH` — no admin rights, but open a new terminal for it to take effect. To pass
options, the script has to become a scriptblock first:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/tiredithumans/crt-query/main/install.ps1))) -Dir C:\tools
```

**Manual download.** Releases ship archives for `x86_64-unknown-linux-gnu`,
`aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`,
`aarch64-unknown-linux-musl`, `aarch64-apple-darwin`, `x86_64-apple-darwin`,
`x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`, plus one `SHA256SUMS`
covering all of them. The `-linux-gnu` archives are glibc builds requiring
**glibc 2.34 or newer** (`getconf GNU_LIBC_VERSION` prints yours). The
`-linux-musl` archives are static and run on any Linux: take one of those on
Alpine or another musl system, or on an older glibc.

```sh
TARGET=x86_64-unknown-linux-gnu        # Apple Silicon: aarch64-apple-darwin
                                       # Alpine, or glibc < 2.34: x86_64-unknown-linux-musl
# `latest` redirects to the newest release, so there is no version to keep
# up to date here. The tag is in the archive name once it lands.
BASE=https://github.com/tiredithumans/crt-query/releases/latest/download
curl -LO "$BASE/SHA256SUMS"
ARCHIVE=$(awk -v t="$TARGET" '$2 ~ t {sub(/^\*?\.\//, "", $2); print $2}' SHA256SUMS)
curl -LO "$BASE/$ARCHIVE"

sha256sum --ignore-missing -c SHA256SUMS   # macOS: shasum -a 256 --ignore-missing -c

tar -xzf "$ARCHIVE"
sudo install -m 0755 "${ARCHIVE%.tar.gz}/crt-query" /usr/local/bin/
```

Every archive also carries a build-provenance attestation signed by the release
workflow. `SHA256SUMS` proves the archives agree with each other; the
attestation is what ties them to the run that built them:

```sh
gh attestation verify "$ARCHIVE" --repo tiredithumans/crt-query
```

Two things that catch people out doing this by hand:

- Gatekeeper quarantine is set by the downloader, not by macOS in general: only
  applications that opt into `LSFileQuarantineEnabled` — browsers, Mail,
  AirDrop — mark what they fetch. `curl` does not, so an archive downloaded the
  way described above carries no `com.apple.quarantine` and needs no `xattr`
  step. If you fetched the archive with a browser instead, clear it with
  `xattr -d com.apple.quarantine /usr/local/bin/crt-query`. Signing status has
  no bearing on this either way.
- `SHA256SUMS` covers one release. Verifying a new archive against the previous
  release's file fails, and should — delete the stale one rather than adding
  flags until it stops complaining.

</details>

## Usage

```sh
# Certificates for a domain or identity, crt.sh style
crt-query search example.com --limit 100

# Several names at once, and only certificates that are still valid
crt-query search example.com example.org --skip-expired

# Everything in one certificate, by crt.sh ID or SHA-256 fingerprint
crt-query cert 22625564176
crt-query cert 5c83f01af4edf38533f0da804bb740960120e9da1129216281a8542aea374bdd

# What is expiring, or recently expired
crt-query expiring example.com example.org --within 30

# The same as a monitoring check: exit 4 when a certificate is running out
# and nothing has replaced it
crt-query --quiet expiring example.com --skip-expired --within 14 \
    --ignore-renewed --fail-on-expiring
```

`expiring` picks certificates by expiry date alone, so a certificate is listed
through its last weeks even when its replacement was issued long ago — which,
with automatic renewal, is always. `--ignore-renewed` leaves out a certificate
when every name it matched is also on a certificate that outlives the
`--within` window (a `*.example.com` certificate counts for `www.example.com`).
It costs one more query per domain, and it only ever removes a row it has seen
a replacement for: if that second query fills `--limit`, a renewed certificate
may still be listed, and a note says so.

`--json` writes JSON to stdout instead of a table, and `--csv <path>`
additionally writes a CSV file. Both are global:

```sh
crt-query search example.com --json | jq '.[].id'
crt-query expiring example.com example.org --within 90 --csv report.csv
```

`search` and `expiring` both take any number of names. Each one is queried
separately — the guest database's statement timeout rules out folding them into
a single query — so `--limit` applies per name. The results merge into one
report, and a certificate matching two of the names appears once, carrying both
matched identities. An empty or whitespace-only name — usually an unset shell
variable — is a usage error (exit 2) rather than a query that finds nothing.
Whitespace around a name and one trailing dot (`example.com.`) are dropped
before it is sent; a control character inside one is a usage error too.
Certificates hold an internationalised name in its ASCII form, so search for
`xn--bcher-kva.de`, not `bücher.de`.

Connection overrides: `--host`, `--port`, `--dbname`, `--user`, or a full
`--db-url postgresql://…`. Set them once in a [config file](#configuration) or
in the environment rather than on every run.

## The search window

The guest database enforces a statement timeout, so every query must stay on the
full-text index and let `LIMIT` terminate early — which rules out a server-side
`ORDER BY`. `LIMIT` therefore takes an *arbitrary* slice of the matching rows, in
practice the oldest. Both search commands bound that slice so it lands on
certificates you care about:

| Flag | Default | Meaning |
| --- | --- | --- |
| `search --valid-since <days>` | 365 | Only certificates still valid within this many days of now |
| `search --all-history` | off | No validity floor; search everything crt.sh holds |
| `search --skip-expired` | off | Only certificates that have not expired — stricter than `--valid-since`, and combines with `--all-history` to mean "everything crt.sh holds that is live today" |
| `expiring --within <days>` | 30 | Look-ahead: certificates expiring within this window |
| `expiring --since-expired <days>` | 30 | Look-back: how far back to include already-expired certificates |
| `expiring --skip-expired` | off | Exclude expired certificates entirely (same as `--since-expired 0`) |

Without the look-back bound, `expiring` matches every certificate that ever
expired, and the `LIMIT` window fills with rows from years ago before reaching
anything close to renewal.

## Output

| | |
| --- | --- |
| Timestamps | UTC everywhere. JSON and CSV carry an explicit offset; table columns are labelled `(UTC)` and truncate to the minute |
| `--json` | Always valid JSON, including `[]` for an empty result and `null` for a missing `cert` ID |
| `--csv` | `search`, `cert` and `expiring` always write the file, header-only when empty, so a scheduled job never re-reads a stale report. The file is written beside the destination and renamed into place once complete, so a run that fails at any point — the write itself included — leaves the previous report untouched, and a reader never sees a partial one. A symlinked destination keeps its link. `check-update` writes a one-row file; `completions` and `cache` write none. `--csv -` writes the CSV to stdout in place of the table, for piping into `grep` or `cut`; it cannot be combined with `--json` |
| CT-log text | Certificate fields are chosen by whoever got the certificate logged, so both the table and the CSV neutralise them: a cell a spreadsheet would evaluate as a formula is prefixed with `'`, and bidirectional overrides and zero-width format characters are written as `\u{202e}`, `\u{200b}` … rather than silently reordering a row or hiding a look-alike character in a domain. A leading `-` is quoted only when the field does not parse as a finite number, so a negative `days_left` is never touched while `-inf` is |
| `completions` | Emits a shell script rather than a record, so it ignores both `--json` and `--csv` and never creates the CSV destination |
| `days_left` | Floored: negative once expired, `0` only within the last 24 hours before expiry |
| Table width | Without `--width` the table fits the terminal, or 120 columns when stdout is a pipe. If every column cannot fit, Serial, Issuer CA ID, Not Before and Common Name are left out in that order, with a note on stderr naming them; a terminal too narrow for what remains still overflows. `--width <cols>` is met exactly, narrowing *or* widening, and always shows every column. JSON and CSV are never trimmed |
| Exit codes | `0` completed, even with no results · `1` failed · `3` no certificate with that crt.sh ID or SHA-256 fingerprint · `4` `expiring --fail-on-expiring` found certificates to report. `2` is clap's usage error, so a malformed command never looks like a missing certificate |

Left to size itself, the table keeps atomic columns — an ID, a hex serial, a
timestamp — off the wrapping list, and holds a floor under the free-text ones so
they cannot be squeezed to a character per line. An explicit `--width` is an
instruction rather than a hint, so it overrides both and is honoured exactly.

Multi-valued columns (matched identities, SANs) reach CSV as one row per value
rather than joined into a field, so the file stays round-trippable. CSV is a
machine format rather than a picture of the table: an empty field means NULL
(the table's `-` is display only), timestamps are full RFC 3339 instants with
seconds, and `days_left` is therefore a genuine integer column. A field that
would begin `=`, `+`, `@`, tab or carriage return is prefixed with `'` so a
spreadsheet treats it as text — certificate subjects come from a public log and
are chosen by whoever got the certificate issued. Negative numbers are never
prefixed. While the tool connects and queries, `connecting to crt.sh:5432…` and
`querying crt.sh:5432 for "example.com"…` go to stderr —
suppressed when stderr is not a terminal, so scheduled runs keep clean logs. For
cron, which mails anything a job writes to stderr, `--quiet` (`-q`) drops every
informational line — the progress lines, empty-result explanations, the
`--limit` note, `wrote N CSV row(s)` — and keeps errors.
Piping into `head`, or quitting `less` early, ends output cleanly.

## Configuration

Connection settings can live in a config file instead of being repeated on every
run: `$XDG_CONFIG_HOME/crt-query/config.toml` (falling back to `~/.config/…`),
or `%APPDATA%\crt-query\config.toml` on Windows.

```toml
# Every key is optional; anything omitted keeps its built-in default.
host = "crt.sh"
port = 5432
dbname = "certwatch"
user = "guest"

# Or set the connection in one go. A db_url overrides the four keys above,
# exactly as --db-url overrides the individual flags.
# db_url = "postgresql://guest@crt.sh:5432/certwatch"
```

Each connection setting can also come from the environment, which suits a
container or a CI job where writing a file is awkward: `CRT_QUERY_HOST`,
`CRT_QUERY_PORT`, `CRT_QUERY_DBNAME`, `CRT_QUERY_USER` and `CRT_QUERY_DB_URL`.
An empty variable counts as unset. They are read only by the subcommands that
connect, so a stray one cannot break `completions` or `cache`, and `--help`
names them without printing their values.

Precedence, highest first: command-line flag, environment variable, config
file, built-in default. A `db_url` sets the whole connection, so it replaces
the host, port, database and user from its own layer and every layer below it.
One given *above* it — `--port` with a `db_url` in the config file, say, or
`CRT_QUERY_HOST` with one there — is an error naming both, rather than a silent
guess at which you meant. A missing file is fine. A file that exists but does not parse is an error — an
unknown or misspelled key fails the run rather than being ignored, so a typo
cannot quietly leave you querying somewhere you did not intend.

The connection and the cache are configurable. Output format, limits and windows
stay on the command line, where the run that produced a report also records how.

## Caching

Results are cached on disk, so asking the same question twice only asks crt.sh
once. crt.sh is a free service on donated infrastructure that refuses
connections and times queries out under load; not re-asking it is the cheapest
way to be a good citizen of it. A cached query is also the one kind that
survives an outage, because it never opens a connection at all.

| | |
|---|---|
| Where | `$XDG_CACHE_HOME/crt-query`, else `~/.cache/crt-query` (`%LOCALAPPDATA%\crt-query\cache` on Windows) |
| Lifetime | one hour for `search`, `expiring` and a `cert` ID that was not found; 30 days for a certificate that `cert` found |
| Inspect | `crt-query cache path` |
| Empty it | `crt-query cache clear` |

```bash
crt-query search example.com              # asks crt.sh
crt-query search example.com              # served locally, no connection
crt-query search example.com --refresh    # re-asks, then re-caches
crt-query search example.com --no-cache   # ignores the cache entirely
```

A certificate that `cert` found gets the long lifetime, because the record at a
given crt.sh ID cannot change. An ID it did not find gets the short one: the
guest database is a replica that runs behind the crt.sh website, so an ID you
have just seen there can be missing from it for a while, and a miss remembered
for a month would go on answering exit `3` long after the certificate arrived.
`--refresh` re-asks straight away.

`search` and `expiring` get the short lifetime because their validity windows —
`--valid-since`, `--within`, `--since-expired` — are evaluated by the server
when the query runs, so **a cached result carries the window as it stood when it
was written**. A certificate that has dropped out of the back of that window
since — expired, under `--skip-expired` — is left out when the cached result is
shown, but one that has entered it since is not there to add. With the default
lifetime that drift stays well inside the day granularity those flags work in;
a longer `cache_ttl_secs` widens it, and `--refresh` recomputes the window now.

Entries are keyed on the host, port and database they came from, so pointing
`--host`, `--dbname` or `--db-url` somewhere else never serves what another
database answered.

Configure it alongside the connection:

```toml
# Turn it off entirely, or change the short lifetime: how long a search, or a
# cert ID that was not found, stays usable.
cache = true
cache_ttl_secs = 3600
```

`--no-cache` overrides the file, and neither affects `cache clear`. Nothing in
the cache can fail a run: a corrupt, stale or unreadable entry is a miss, and an
unwritable cache directory is a skipped write.

The directory is created owner-only where the platform has a notion of it. The
certificates in it are public, but the list of names you searched for is not.

## Staying current

`crt-query check-update` reports whether a newer release exists, and exits `0`
either way — being out of date is a report, not a failure. It is the only
subcommand that contacts anything other than crt.sh, and only when you ask;
nothing checks in the background. It reads which release
`github.com/tiredithumans/crt-query/releases/latest` redirects to — the
redirect the install scripts rely on too — rather than asking GitHub's API,
whose per-IP limit on unauthenticated requests a shared address can use up.

It shells out to the system `curl` — the only path in this tool that runs an
external program. On Windows it runs `%SystemRoot%\System32\curl.exe` by its
full path, which ships with Windows 10 1803 and later and with Windows 11. Only
if that file is missing, or `SystemRoot` is unset or not an absolute drive path
(`C:\…`), does it fall back to a bare `curl`, and Rust resolves that name by
looking in the directory holding `crt-query.exe` before `System32` and before
`PATH` — so on such a system a `curl.exe` beside `crt-query.exe` is the one
that runs. Everywhere else `curl` has to be on `PATH`. `--json` gives
`current`, `latest`, `update_available` and `release_url` for a scheduled
check.

To upgrade, re-run whatever you installed with: `brew upgrade crt-query`,
`install.sh`, `install.ps1`, or `cargo install --locked --git … --force`.

There is deliberately no `crt-query self-update`. A tool that downloads and
executes replacement code hands a compromised release channel a free upgrade to
code execution on every machine that runs it; re-running an installer that
verifies what it fetches costs one line and does not.

## Shell completions

Homebrew installs the bash, zsh and fish scripts for you. Otherwise:

```sh
# zsh: ~/.zshrc needs `fpath+=(~/.zfunc)` before `compinit`
mkdir -p ~/.zfunc && crt-query completions zsh > ~/.zfunc/_crt-query

# bash, with the bash-completion package installed
mkdir -p ~/.local/share/bash-completion/completions
crt-query completions bash > ~/.local/share/bash-completion/completions/crt-query

# fish
crt-query completions fish > ~/.config/fish/completions/crt-query.fish
```

For PowerShell, add this line to `$PROFILE`:

```powershell
crt-query completions powershell | Out-String | Invoke-Expression
```

`elvish` works too. `crt-query completions --help` repeats these.

## Notes on the data

**Deduplication.** crt.sh stores the precertificate and the final leaf
certificate as separate rows, and identity searches return one row per matched
identity. By default the tool groups rows by certificate and collapses
precert/leaf pairs sharing `(issuer CA, serial)` — RFC 6962 requires both to
carry the same serial — keeping the lowest crt.sh ID. A pair is only collapsed
when its validity windows agree too, so a serial collision between genuinely
different certificates keeps both — unless the colliding certificates happen to
share a validity window as well, which the tool cannot tell apart from a real
precert/leaf pair. Like the dedup itself, this is best-effort. `--no-dedupe`
shows the raw rows.

**It is a shared public service.** crt.sh enforces statement timeouts and
connection limits, and is intermittently slow or unreachable. The tool retries
connections (not queries), keeps every query on the full-text index, and never
sorts server-side; sorting and dedup happen client-side over at most `--limit`
rows per name (100 by default for `search`, 500 for `expiring`). Dedup is
best-effort within that window: a precert/leaf pair uses up two of its rows,
and when only one half falls inside it that half is shown on its own.

The database is reached directly, over outbound TCP port 5432. A network that
only lets web traffic out — many office and guest networks — blocks it, and the
tool then reports that nothing answered.

A connection is retried up to five times, backing off from 250ms to 2s with a
little jitter, and the whole connect phase is bounded so an unreachable host
fails promptly rather than hanging. **A failed attempt is not reported unless
every attempt fails** — being refused a client slot and getting one on the
retry is the shared database working as designed, not something to read an
error about. When no attempt connects, the single error names the host and
every distinct cause behind it.

**Wildcards.** A `*` is not one: `*.example.com` matches only identities that
contain that text, which is to say wildcard certificates. Search `example.com`
to find every name under it. `%` and `_` in a search term act as SQL wildcards in the
substring identity match — but every term must also satisfy the full-text
identity predicate that keeps the query on crt.sh's index, and that predicate
reads `%` and `_` as word breaks. Typo repair like `example_com` works; a
term of only wildcards (`%` or `_`) matches nothing, unlike the crt.sh
website, where `%` lists everything.

## Build

Requires Rust 1.100.1+ (pinned via `rust-toolchain.toml`) and
[`just`](https://just.systems).

```sh
just build-release   # binary lands in target/release/crt-query
just build-musl      # Linux only: static binary in target/<cpu>-unknown-linux-musl/release/
just verify          # fmt-check · lint · test · lint-scripts · doc — offline
just verify-full     # adds cargo-audit + cargo-deny (needs network)
```

`just --list` shows every recipe. `lint-scripts` covers `install.sh`,
`install.ps1`, the Homebrew formula generator and the release checks in
`scripts/`; it needs `shellcheck` and `pwsh` on PATH. `doc` runs rustdoc over
every item, private ones included, with warnings as errors, so a doc comment
linking to an item that does not exist fails the gate.

Every test is offline and never contacts crt.sh — it is a shared public service
on donated infrastructure, and a test suite pointed at it would be both flaky
and rude.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). It covers the setup, the gates, and the
constraints behind the SQL worth reading before changing a query. Participation
is governed by the [Code of Conduct](CODE_OF_CONDUCT.md).

## Security

Report vulnerabilities privately — see [SECURITY.md](.github/SECURITY.md). Do
not open a public issue.

GitHub Actions are pinned to full commit SHAs, dependencies are locked by version
and checksum, and `cargo-audit` plus `cargo-deny` run on every PR and weekly.
Dependabot keeps the pins moving.

## License

[Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
