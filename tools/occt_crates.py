#!/usr/bin/env python3
"""Validate and refresh the OCCT Rust ecosystem catalogue.

Usage
-----
    python3 tools/occt_crates.py --check
    python3 tools/occt_crates.py --refresh
    GITHUB_TOKEN=... python3 tools/occt_crates.py --refresh
    python3 tools/occt_crates.py --markdown            # writes docs/occt-crates.md
    python3 tools/occt_crates.py --markdown -          # prints Markdown to stdout
    python3 tools/occt_crates.py --discover            # search crates.io and GitHub
    python3 tools/occt_crates.py --discover-json       # write docs/occt-candidates.json

The JSON is curated. A refresh only fills fields under ``popularity`` (plus a
few API version fields); it never rewrites notes, evidence, ``used_by_*`` or
confidence. ``--check`` is offline and validates the structure and cross-file
references, so it is safe for CI.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
CRATES_PATH = DOCS / "occt-crates.json"
PROJECTS_PATH = DOCS / "occt-projects.json"
MARKDOWN_PATH = DOCS / "occt-crates.md"

USER_AGENT = (
    "ferrocad-occt-crates/1 "
    "(+https://github.com/ferrocad/ferrocad_occt_cxx)"
)
CONFIDENCE = {"documented", "observed", "inferred", "unverified"}
GITHUB_RE = re.compile(r"^https?://github\.com/([^/]+)/([^/#?]+)")
_GITHUB_CACHE: dict[str, Any] = {}
RELEVANT_RE = re.compile(r"\b(occt|opencascade|cadrum)\b", re.IGNORECASE)
NON_BINDING_RE = re.compile(
    r"\b(pure[- ]rust|no occt|no opencascade|occt[- ]free|feature parity|"
    r"inspired by (?:open ?cascade|occt)|"
    r"in place of (?:open ?cascade|occt)|"
    r"port(?:ed)? (?:of|from) (?:open ?cascade|occt)|"
    r"from scratch in rust|"
    r"overclock\w*|stress[- ]test\w*|ocbase|cinebench|prime95|y-cruncher)\b",
    re.IGNORECASE,
)

# Queries for `--discover`. They are deliberately broad: the filter above keeps
# only names/descriptions/keywords that mention OCCT, OpenCASCADE or cadrum.
CRATE_SEARCH_QUERIES = (
    "opencascade",
    "opencascade-rs",
    "occt",
    "occt-rs",
    "occt-wasm",
    "opencascade-sys",
    "occt-sys",
    "occt-bridge",
    "cadrum",
    "cascade cad",
)
GITHUB_SEARCH_QUERIES = (
    "opencascade language:Rust",
    "occt language:Rust",
    "opencascade-rs language:Rust",
    "occt-wasm",
    "occt.ts",
    "opencascade-sys language:Rust",
    "cadrum",
    "brep occt",
)


# ---------------------------------------------------------------------------
# I/O
# ---------------------------------------------------------------------------


def load_json(path: Path) -> dict[str, Any]:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        raise SystemExit(f"missing {path}")
    except json.JSONDecodeError as exc:
        raise SystemExit(f"invalid JSON in {path}: {exc}")


def write_json(path: Path, data: dict[str, Any]) -> None:
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def today() -> str:
    return dt.date.today().isoformat()


# ---------------------------------------------------------------------------
# HTTP
# ---------------------------------------------------------------------------


def _request(url: str, token: str | None, timeout: float) -> urllib.request.Request:
    headers = {"User-Agent": USER_AGENT, "Accept": "application/json"}
    if "api.github.com" in url:
        headers["Accept"] = "application/vnd.github+json"
        headers["X-GitHub-Api-Version"] = "2022-11-28"
        if token:
            headers["Authorization"] = f"Bearer {token}"
    return urllib.request.Request(url, headers=headers)


def request_json(
    url: str, token: str | None = None, timeout: float = 30.0, retries: int = 2
) -> Any | None:
    """Fetch JSON, returning None for a 404 and raising on other failures."""
    last_error: Exception | None = None
    for attempt in range(retries + 1):
        try:
            with urllib.request.urlopen(_request(url, token, timeout), timeout=timeout) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            if exc.code == 404:
                return None
            if exc.code in (403, 429) and attempt < retries:
                time.sleep(2.0 * (attempt + 1))
                last_error = exc
                continue
            raise
        except (urllib.error.URLError, TimeoutError, json.JSONDecodeError) as exc:
            last_error = exc
            if attempt < retries:
                time.sleep(1.0 * (attempt + 1))
                continue
            raise
    if last_error:
        raise last_error
    return None


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------


def crate_name(entry: dict[str, Any]) -> str | None:
    url = entry.get("crates_io")
    if not url:
        return None
    path = urllib.parse.urlparse(url).path.rstrip("/")
    return path.split("/")[-1] or entry.get("name")


def github_repo(url: str | None) -> tuple[str, str] | None:
    if not url:
        return None
    match = GITHUB_RE.match(url)
    if not match:
        return None
    owner, repo = match.group(1), match.group(2)
    if repo.endswith(".git"):
        repo = repo[:-4]
    return owner, repo


def ensure_popularity(entry: dict[str, Any]) -> dict[str, Any]:
    pop = entry.setdefault("popularity", {})
    pop.setdefault("collected_at", None)
    pop.setdefault("github", {})
    pop.setdefault("crates_io", {"downloads": None, "recent_downloads": None, "reverse_dependencies": None})
    pop.setdefault("qualitative", [])
    return pop


def mark_collected(entry: dict[str, Any]) -> None:
    ensure_popularity(entry)["collected_at"] = today()


def refresh_crates_io(entry: dict[str, Any], token: str | None, timeout: float) -> None:
    name = crate_name(entry)
    if not name:
        return
    payload = request_json(
        f"https://crates.io/api/v1/crates/{urllib.parse.quote(name)}", token, timeout
    )
    if not payload or "crate" not in payload:
        return
    crate = payload["crate"]
    pop = ensure_popularity(entry)
    cio = pop.setdefault("crates_io", {})
    cio["downloads"] = crate.get("downloads")
    cio["recent_downloads"] = crate.get("recent_downloads")
    cio["max_version"] = crate.get("max_version")
    cio["newest_version"] = crate.get("newest_version")
    cio["updated_at"] = crate.get("updated_at")

    rev = request_json(
        f"https://crates.io/api/v1/crates/{urllib.parse.quote(name)}/reverse_dependencies"
        "?page=1&per_page=1",
        token,
        timeout,
    )
    if isinstance(rev, dict):
        cio["reverse_dependencies"] = (rev.get("meta") or {}).get("total")
    mark_collected(entry)


def refresh_github(entry: dict[str, Any], token: str | None, timeout: float) -> None:
    parts = github_repo(entry.get("repository"))
    if not parts:
        return
    owner, repo = parts
    key = f"{owner}/{repo}"
    if key in _GITHUB_CACHE:
        payload = _GITHUB_CACHE[key]
    else:
        payload = request_json(f"https://api.github.com/repos/{owner}/{repo}", token, timeout)
        _GITHUB_CACHE[key] = payload
    if not payload:
        return
    pop = ensure_popularity(entry)
    gh = pop.setdefault("github", {})
    gh["repo"] = f"{owner}/{repo}"
    gh["stars"] = payload.get("stargazers_count")
    gh["forks"] = payload.get("forks_count")
    gh["open_issues"] = payload.get("open_issues_count")
    gh["pushed_at"] = payload.get("pushed_at")
    gh["archived"] = payload.get("archived")
    gh["default_branch"] = payload.get("default_branch")
    license_info = payload.get("license") or {}
    gh["license"] = license_info.get("spdx_id")
    mark_collected(entry)


def refresh_entries(
    entries: list[dict[str, Any]],
    token: str | None,
    timeout: float,
    only: set[str],
    do_crates_io: bool,
) -> int:
    count = 0
    for entry in entries:
        entry_id = entry.get("id")
        if only and entry_id not in only:
            continue
        if do_crates_io and entry.get("crates_io"):
            try:
                refresh_crates_io(entry, token, timeout)
            except Exception as exc:  # noqa: BLE001 - report and keep going
                print(f"warning: crates.io refresh failed for {entry_id}: {exc}", file=sys.stderr)
        try:
            refresh_github(entry, token, timeout)
        except Exception as exc:  # noqa: BLE001 - report and keep going
            print(f"warning: GitHub refresh failed for {entry_id}: {exc}", file=sys.stderr)
        count += 1
    return count


# ---------------------------------------------------------------------------
# Discovery
# ---------------------------------------------------------------------------


def search_crates_io(
    query: str, token: str | None, timeout: float, per_page: int = 100
) -> list[dict[str, Any]]:
    url = (
        "https://crates.io/api/v1/crates?q="
        + urllib.parse.quote(query)
        + f"&per_page={per_page}&sort=downloads"
    )
    payload = request_json(url, token, timeout)
    if not isinstance(payload, dict):
        return []
    return payload.get("crates") or []


def search_github_repositories(
    query: str, token: str | None, timeout: float, per_page: int = 50
) -> list[dict[str, Any]]:
    url = (
        "https://api.github.com/search/repositories?q="
        + urllib.parse.quote(query)
        + f"&sort=stars&order=desc&per_page={per_page}"
    )
    payload = request_json(url, token, timeout)
    if not isinstance(payload, dict):
        return []
    return payload.get("items") or []


def discover(
    crates: dict[str, Any], projects: dict[str, Any], token: str | None, timeout: float
) -> dict[str, Any]:
    """Search public registries and return candidates not already curated."""
    crate_names = {
        entry.get("name") for entry in crates.get("crates", []) if entry.get("name")
    }
    repo_ids = {
        entry.get("id") for entry in crates.get("repositories", []) if entry.get("id")
    }
    repo_urls = {
        entry.get("repository")
        for entry in crates.get("repositories", [])
        if entry.get("repository")
    }
    # The catalogue also knows non-Rust bindings and downstream projects; without
    # these, discovery reports CadQuery/OCP/QymCAD/etc. as "new" on every run.
    for entry in crates.get("other_bindings", []):
        url = entry.get("repository")
        if url:
            repo_urls.add(url)
            parts = github_repo(url)
            if parts:
                repo_ids.add(f"{parts[0]}/{parts[1]}")
    # A source-only crate still lives in a repository; include it so discovery
    # does not report it as new on every run.
    for entry in crates.get("crates", []):
        url = entry.get("repository")
        if url:
            repo_urls.add(url)
            parts = github_repo(url)
            if parts:
                repo_ids.add(f"{parts[0]}/{parts[1]}")
    for key in ("projects", "watchlist", "other_projects"):
        for entry in projects.get(key, []):
            url = entry.get("repository")
            if url:
                repo_urls.add(url)
                parts = github_repo(url)
                if parts:
                    repo_ids.add(f"{parts[0]}/{parts[1]}")

    crate_hits: dict[str, dict[str, Any]] = {}
    for query in CRATE_SEARCH_QUERIES:
        try:
            items = search_crates_io(query, token, timeout)
        except Exception as exc:  # noqa: BLE001 - report and keep going
            print(f"warning: crates.io search failed for {query!r}: {exc}", file=sys.stderr)
            continue
        for item in items:
            name = item.get("name")
            if not name:
                continue
            text = " ".join(
                [
                    name,
                    item.get("description") or "",
                    " ".join(item.get("keywords") or []),
                ]
            )
            if not RELEVANT_RE.search(text):
                continue
            if NON_BINDING_RE.search(text):
                continue
            rec = crate_hits.get(name)
            if rec is None:
                rec = {
                    "name": name,
                    "max_version": item.get("max_version"),
                    "downloads": item.get("downloads"),
                    "recent_downloads": item.get("recent_downloads"),
                    "updated_at": item.get("updated_at"),
                    "repository": item.get("repository"),
                    "description": item.get("description"),
                    "license": item.get("license"),
                    "in_catalogue": name in crate_names,
                    "queries": [],
                }
                crate_hits[name] = rec
            if query not in rec["queries"]:
                rec["queries"].append(query)

    repo_hits: dict[str, dict[str, Any]] = {}
    for query in GITHUB_SEARCH_QUERIES:
        try:
            items = search_github_repositories(query, token, timeout)
        except Exception as exc:  # noqa: BLE001 - report and keep going
            print(f"warning: GitHub search failed for {query!r}: {exc}", file=sys.stderr)
            continue
        for item in items:
            full_name = item.get("full_name")
            if not full_name:
                continue
            if NON_BINDING_RE.search(item.get("description") or ""):
                continue
            text = " ".join(
                [
                    full_name,
                    item.get("description") or "",
                    " ".join(item.get("topics") or []),
                ]
            )
            if not RELEVANT_RE.search(text):
                continue
            rec = repo_hits.get(full_name)
            if rec is None:
                rec = {
                    "full_name": full_name,
                    "html_url": item.get("html_url"),
                    "description": item.get("description"),
                    "language": item.get("language"),
                    "stars": item.get("stargazers_count"),
                    "forks": item.get("forks_count"),
                    "open_issues": item.get("open_issues_count"),
                    "pushed_at": item.get("pushed_at"),
                    "archived": item.get("archived"),
                    "in_catalogue": full_name in repo_ids
                    or item.get("html_url") in repo_urls,
                    "queries": [],
                }
                repo_hits[full_name] = rec
            if query not in rec["queries"]:
                rec["queries"].append(query)

    return {
        "generated_at": today(),
        "queries": {
            "crates_io": list(CRATE_SEARCH_QUERIES),
            "github": list(GITHUB_SEARCH_QUERIES),
        },
        "crates_io": sorted(
            crate_hits.values(),
            key=lambda row: row.get("downloads") or 0,
            reverse=True,
        ),
        "github": sorted(
            repo_hits.values(),
            key=lambda row: row.get("stars") or 0,
            reverse=True,
        ),
    }


def print_discovery(report: dict[str, Any]) -> None:
    new_crates = [row for row in report.get("crates_io", []) if not row.get("in_catalogue")]
    new_repos = [row for row in report.get("github", []) if not row.get("in_catalogue")]
    print(
        f"crates.io: {len(report.get('crates_io', []))} relevant hits, "
        f"{len(new_crates)} not in the catalogue"
    )
    for row in new_crates[:25]:
        print(
            f"  NEW {row.get('name', ''):<30} "
            f"{str(row.get('max_version') or '-'):<12} "
            f"downloads={row.get('downloads') or 0:>9}  {row.get('repository') or ''}"
        )
    print(
        f"GitHub: {len(report.get('github', []))} relevant repositories, "
        f"{len(new_repos)} not in the catalogue"
    )
    for row in new_repos[:25]:
        print(
            f"  NEW {row.get('full_name', ''):<45} "
            f"stars={row.get('stars') or 0:>6}  {row.get('html_url') or ''}"
        )


# ---------------------------------------------------------------------------
# Validation
# ---------------------------------------------------------------------------


def _require(entry: dict[str, Any], field: str, where: str, errors: list[str]) -> None:
    if not entry.get(field):
        errors.append(f"{where}: missing {field}")


def _check_url(url: Any, where: str, errors: list[str]) -> None:
    if url is not None and not (isinstance(url, str) and url.startswith(("http://", "https://"))):
        errors.append(f"{where}: not an http(s) URL: {url!r}")


def validate(crates: dict[str, Any], projects: dict[str, Any]) -> list[str]:
    errors: list[str] = []

    for doc, label in ((crates, "crates"), (projects, "projects")):
        if doc.get("schema_version") != 1:
            errors.append(f"{label}: schema_version must be 1")
        if not isinstance(doc.get("generated_at"), str):
            errors.append(f"{label}: generated_at must be a date string")

    crate_list = crates.get("crates")
    repo_list = crates.get("repositories")
    other_list = crates.get("other_bindings")
    if not isinstance(crate_list, list):
        errors.append("crates: 'crates' must be a list")
        crate_list = []
    if not isinstance(repo_list, list):
        errors.append("crates: 'repositories' must be a list")
        repo_list = []
    if not isinstance(other_list, list):
        errors.append("crates: 'other_bindings' must be a list")
        other_list = []

    crate_ids = {entry.get("id") for entry in crate_list if entry.get("id")}
    repo_ids = {entry.get("id") for entry in repo_list if entry.get("id")}
    other_ids = {entry.get("id") for entry in other_list if entry.get("id")}
    project_ids = {
        entry.get("id")
        for key in ("projects", "watchlist", "other_projects")
        for entry in projects.get(key, [])
        if isinstance(entry, dict) and entry.get("id")
    }

    if len(crate_ids) != len(crate_list):
        errors.append("crates: duplicate or missing crate ids")
    if len(repo_ids) != len(repo_list):
        errors.append("crates: duplicate or missing repository ids")
    if len(other_ids) != len(other_list):
        errors.append("crates: duplicate or missing other_binding ids")

    for entry in crate_list:
        where = f"crate {entry.get('id', '?')}"
        for field in ("id", "name", "kind", "layer", "status", "summary", "confidence"):
            _require(entry, field, where, errors)
        if not entry.get("repository") and not entry.get("crates_io"):
            errors.append(f"{where}: needs repository or crates_io")
        for field in ("binding", "versions", "evidence", "used_by_crates", "used_by_projects"):
            if field not in entry:
                errors.append(f"{where}: missing {field}")
        _check_url(entry.get("repository"), f"{where}.repository", errors)
        _check_url(entry.get("crates_io"), f"{where}.crates_io", errors)
        _check_url(entry.get("docs_rs"), f"{where}.docs_rs", errors)
        if entry.get("confidence") not in CONFIDENCE:
            errors.append(f"{where}: invalid confidence {entry.get('confidence')!r}")
        if "popularity" not in entry:
            errors.append(f"{where}: missing popularity")
        for key in entry.get("used_by_crates", []):
            if key not in crate_ids:
                errors.append(f"{where}: used_by_crates references unknown {key!r}")
        for key in entry.get("related_crates", []):
            if key not in crate_ids:
                errors.append(f"{where}: related_crates references unknown {key!r}")
        for key in entry.get("used_by_projects", []):
            if key not in project_ids:
                errors.append(f"{where}: used_by_projects references unknown {key!r}")
        for ev in entry.get("evidence", []):
            _check_url(ev.get("url"), f"{where}.evidence", errors)

    for entry in repo_list:
        where = f"repository {entry.get('id', '?')}"
        for field in ("id", "name", "kind", "status", "summary", "repository", "confidence"):
            _require(entry, field, where, errors)
        for field in ("crates", "evidence"):
            if field not in entry:
                errors.append(f"{where}: missing {field}")
        _check_url(entry.get("repository"), f"{where}.repository", errors)
        if entry.get("confidence") not in CONFIDENCE:
            errors.append(f"{where}: invalid confidence {entry.get('confidence')!r}")
        for key in entry.get("crates", []):
            if key not in crate_ids:
                errors.append(f"{where}: references unknown crate {key!r}")
        for ev in entry.get("evidence", []):
            _check_url(ev.get("url"), f"{where}.evidence", errors)

    for entry in other_list:
        where = f"other binding {entry.get('id', '?')}"
        for field in ("id", "name", "language", "kind", "status", "summary", "repository", "confidence"):
            _require(entry, field, where, errors)
        if "evidence" not in entry:
            errors.append(f"{where}: missing evidence")
        _check_url(entry.get("repository"), f"{where}.repository", errors)
        if entry.get("confidence") not in CONFIDENCE:
            errors.append(f"{where}: invalid confidence {entry.get('confidence')!r}")
        for ev in entry.get("evidence", []):
            _check_url(ev.get("url"), f"{where}.evidence", errors)

    for key in ("projects", "watchlist", "other_projects"):
        entries = projects.get(key)
        if not isinstance(entries, list):
            errors.append(f"projects: '{key}' must be a list")
            continue
        for entry in entries:
            where = f"project {entry.get('id', '?')}"
            for field in ("id", "name", "repository", "kind", "status", "confidence"):
                _require(entry, field, where, errors)
            # `language` may be unknown, and watchlist entries intentionally have
            # empty `uses` / `uses_other`; require the keys, not non-empty values.
            for field in ("language", "uses", "uses_other", "evidence"):
                if field not in entry:
                    errors.append(f"{where}: missing {field}")
            _check_url(entry.get("repository"), f"{where}.repository", errors)
            if entry.get("confidence") not in CONFIDENCE:
                errors.append(f"{where}: invalid confidence {entry.get('confidence')!r}")
            for crate_id in entry.get("uses", []):
                if crate_id not in crate_ids:
                    errors.append(f"{where}: uses unknown crate {crate_id!r}")
            for binding_id in entry.get("uses_other", []):
                if binding_id not in other_ids:
                    errors.append(f"{where}: uses_other references unknown binding {binding_id!r}")
            for ev in entry.get("evidence", []):
                _check_url(ev.get("url"), f"{where}.evidence", errors)

    if len(project_ids) != sum(
        len(projects.get(key, [])) for key in ("projects", "watchlist", "other_projects")
    ):
        errors.append("projects: duplicate or missing project ids")

    return errors


# ---------------------------------------------------------------------------
# Markdown
# ---------------------------------------------------------------------------


def md_cell(value: Any) -> str:
    if value is None:
        return "-"
    if isinstance(value, list):
        value = ", ".join(str(v) for v in value)
    return str(value).replace("|", "\\|").replace("\n", " ")


def fmt_num(value: Any) -> str:
    return "-" if value is None else f"{value:,}"


def crate_link(entry: dict[str, Any]) -> str:
    url = entry.get("crates_io") or entry.get("repository") or ""
    return f"[{entry.get('name', entry.get('id'))}]({url})" if url else str(entry.get("name", entry.get("id")))


def render_markdown(crates: dict[str, Any], projects: dict[str, Any]) -> str:
    lines: list[str] = []
    lines.append("# OCCT in Rust: crate and project map")
    lines.append("")
    lines.append(
        f"Generated from `docs/occt-crates.json` and `docs/occt-projects.json` on "
        f"{crates.get('generated_at', 'unknown')}. Edit the JSON, not this file."
    )
    lines.append("")
    lines.append(crates.get("about", {}).get("caveat", ""))
    lines.append("")
    lines.append(
        "For a hand-written, curated tour of the highlighted bindings and "
        "projects, see [`occt-highlights.md`](occt-highlights.md)."
    )
    lines.append("")
    lines.append("## Crates and repositories")
    lines.append("")
    lines.append("| Crate | Layer | Binding | OCCT | Status | GitHub stars | crates.io downloads | Used by |")
    lines.append("| --- | --- | --- | --- | --- | ---: | ---: | --- |")
    for entry in crates.get("crates", []):
        pop = entry.get("popularity") or {}
        gh = pop.get("github") or {}
        cio = pop.get("crates_io") or {}
        binding = entry.get("binding") or {}
        lines.append(
            "| "
            + " | ".join(
                [
                    crate_link(entry),
                    md_cell(entry.get("layer")),
                    md_cell(binding.get("method")),
                    md_cell(binding.get("occt_versions")),
                    md_cell(entry.get("status")),
                    fmt_num(gh.get("stars")),
                    fmt_num(cio.get("downloads")),
                    md_cell(
                        (entry.get("used_by_crates") or [])
                        + (entry.get("used_by_projects") or [])
                    ),
                ]
            )
            + " |"
        )
    lines.append("")
    lines.append("### Forks and source repositories")
    lines.append("")
    lines.append("| Repository | Kind | Status | Crates | Evidence |")
    lines.append("| --- | --- | --- | --- | --- |")
    for entry in crates.get("repositories", []):
        ev = (entry.get("evidence") or [{}])[0].get("url", "")
        lines.append(
            "| "
            + " | ".join(
                [
                    f"[{entry.get('name', entry.get('id'))}]({entry.get('repository', '')})",
                    md_cell(entry.get("kind")),
                    md_cell(entry.get("status")),
                    md_cell(entry.get("crates")),
                    ev,
                ]
            )
            + " |"
        )
    lines.append("")
    lines.append("## Downstream projects")
    lines.append("")
    lines.append("| Project | Language | Uses | Confidence | Evidence |")
    lines.append("| --- | --- | --- | --- | --- |")
    for entry in projects.get("projects", []):
        ev = (entry.get("evidence") or [{}])[0].get("url", "")
        lines.append(
            "| "
            + " | ".join(
                [
                    f"[{entry.get('name', entry.get('id'))}]({entry.get('repository', '')})",
                    md_cell(entry.get("language")),
                    md_cell((entry.get("uses") or []) + (entry.get("uses_other") or [])),
                    md_cell(entry.get("confidence")),
                    ev,
                ]
            )
            + " |"
        )
    lines.append("")
    lines.append("## Watchlist")
    lines.append("")
    lines.append("Projects that use OCCT but whose binding or crate was not identified.")
    lines.append("")
    lines.append("| Project | Language | OCCT usage | Confidence | Evidence |")
    lines.append("| --- | --- | --- | --- | --- |")
    for entry in projects.get("watchlist", []):
        ev = (entry.get("evidence") or [{}])[0].get("url", "")
        lines.append(
            "| "
            + " | ".join(
                [
                    f"[{entry.get('name', entry.get('id'))}]({entry.get('repository', '')})",
                    md_cell(entry.get("language")),
                    md_cell(entry.get("occt_usage")),
                    md_cell(entry.get("confidence")),
                    ev,
                ]
            )
            + " |"
        )
    lines.append("")
    lines.append("## Non-Rust bindings (context)")
    lines.append("")
    lines.append("| Binding | Language | Status | Repository |")
    lines.append("| --- | --- | --- | --- |")
    for entry in crates.get("other_bindings", []):
        lines.append(
            "| "
            + " | ".join(
                [
                    entry.get("name", entry.get("id", "")),
                    md_cell(entry.get("language")),
                    md_cell(entry.get("status")),
                    entry.get("repository", ""),
                ]
            )
            + " |"
        )
    lines.append("")
    lines.append("## Refresh")
    lines.append("")
    lines.append("```sh")
    lines.append("python3 tools/occt_crates.py --check")
    lines.append("GITHUB_TOKEN=... python3 tools/occt_crates.py --refresh")
    lines.append("python3 tools/occt_crates.py --discover")
    lines.append("python3 tools/occt_crates.py --markdown")
    lines.append("```")
    lines.append("")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="validate the JSON offline")
    parser.add_argument("--refresh", action="store_true", help="fetch crates.io and GitHub signals")
    parser.add_argument(
        "--markdown",
        nargs="?",
        const=str(MARKDOWN_PATH),
        default=None,
        help="write Markdown (default: docs/occt-crates.md); use '-' for stdout",
    )
    parser.add_argument("--only", action="append", default=[], metavar="ID", help="refresh one id")
    parser.add_argument(
        "--discover",
        action="store_true",
        help="search crates.io and GitHub for crates/repositories not yet curated",
    )
    parser.add_argument(
        "--discover-json",
        nargs="?",
        const=str(DOCS / "occt-candidates.json"),
        default=None,
        help="write the discovery report (default: docs/occt-candidates.json)",
    )
    parser.add_argument("--timeout", type=float, default=30.0, help="HTTP timeout in seconds")
    args = parser.parse_args(argv)

    crates = load_json(CRATES_PATH)
    projects = load_json(PROJECTS_PATH)

    errors = validate(crates, projects)
    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        return 1

    if args.discover or args.discover_json is not None:
        token = os.environ.get("GITHUB_TOKEN")
        report = discover(crates, projects, token, args.timeout)
        print_discovery(report)
        if args.discover_json is not None:
            path = Path(args.discover_json)
            path.write_text(
                json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
            )
            print(f"wrote {path}")

    if args.refresh:
        token = os.environ.get("GITHUB_TOKEN")
        only = set(args.only)
        n_crates = refresh_entries(crates.get("crates", []), token, args.timeout, only, True)
        n_repos = refresh_entries(crates.get("repositories", []), token, args.timeout, only, False)
        n_other = refresh_entries(crates.get("other_bindings", []), token, args.timeout, only, False)
        n_projects = 0
        for key in ("projects", "watchlist", "other_projects"):
            n_projects += refresh_entries(
                projects.get(key, []), token, args.timeout, only, False
            )
        stamp = today()
        crates["generated_at"] = stamp
        projects["generated_at"] = stamp
        write_json(CRATES_PATH, crates)
        write_json(PROJECTS_PATH, projects)
        print(
            f"refreshed {n_crates} crates, {n_repos} repositories, "
            f"{n_other} other bindings, {n_projects} projects"
        )

    if args.markdown is not None:
        text = render_markdown(crates, projects)
        if args.markdown == "-":
            print(text)
        else:
            path = Path(args.markdown)
            path.write_text(text + ("" if text.endswith("\n") else "\n"), encoding="utf-8")
            print(f"wrote {path}")

    if not (args.refresh or args.markdown or args.discover or args.discover_json is not None):
        print(
            f"ok: {len(crates.get('crates', []))} crates, "
            f"{len(crates.get('repositories', []))} repositories, "
            f"{len(crates.get('other_bindings', []))} other bindings, "
            f"{sum(len(projects.get(k, [])) for k in ('projects', 'watchlist', 'other_projects'))} projects"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
