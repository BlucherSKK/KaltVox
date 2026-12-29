#!/usr/bin/env python3
# Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# This file is part of KaltVox.
#
# KaltVox is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# KaltVox is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with KaltVox. If not, see <https://www.gnu.org/licenses/>.

"""Combine nightly QA artifacts into a single self-contained HTML report."""

from __future__ import annotations

import argparse
import datetime as dt
import html
import json
import pathlib
import re
from typing import Any


def read_text(path: pathlib.Path, limit: int = 200_000) -> str:
    if not path.is_file():
        return ""
    data = path.read_text(encoding="utf-8", errors="replace")
    if len(data) > limit:
        return data[:limit] + f"\n... [truncated {len(data) - limit} chars] ...\n"
    return data


def read_json(path: pathlib.Path) -> Any:
    if not path.is_file():
        return None
    try:
        return json.loads(path.read_text(encoding="utf-8", errors="replace"))
    except json.JSONDecodeError:
        return None


def find_first(base: pathlib.Path, *names: str) -> pathlib.Path | None:
    if not base.exists():
        return None
    for name in names:
        direct = base / name
        if direct.is_file():
            return direct
    for name in names:
        matches = sorted(base.rglob(name))
        for m in matches:
            if m.is_file():
                return m
    return None


def esc(value: Any) -> str:
    return html.escape(str(value), quote=True)


def badge(status: str) -> str:
    norm = status.upper()
    if norm in {"PASS", "OK", "CLEAN"}:
        cls = "badge-pass"
    elif norm in {"WARN", "PARTIAL", "MISSING"}:
        cls = "badge-warn"
    else:
        cls = "badge-fail"
    return f'<span class="badge {cls}">{esc(norm)}</span>'


def parse_ui_qa(base: pathlib.Path) -> dict[str, Any]:
    summary_path = find_first(base, "ui-summary.json")
    log_path = find_first(base, "ui-qa.log")
    data = read_json(summary_path) if summary_path else None
    log_txt = read_text(log_path) if log_path else ""
    if not isinstance(data, dict) and not log_txt:
        return {
            "status": "MISSING",
            "typecheck_exit": None,
            "bundle_exit": None,
            "bundle_bytes": 0,
            "syntax_exit": None,
            "test_exit": None,
            "tests_passed": 0,
            "tests_failed": 0,
            "ts_files": 0,
            "ts_max_lines": 0,
            "log": "",
        }
    if not isinstance(data, dict):
        return {
            "status": "FAIL",
            "typecheck_exit": None,
            "bundle_exit": None,
            "bundle_bytes": 0,
            "syntax_exit": None,
            "test_exit": None,
            "tests_passed": 0,
            "tests_failed": 0,
            "ts_files": 0,
            "ts_max_lines": 0,
            "log": log_txt,
        }

    tc_rc = int(data.get("typecheck_exit", 1))
    bundle_rc = int(data.get("bundle_exit", 1))
    syntax_rc = int(data.get("syntax_exit", 1))
    test_rc = int(data.get("test_exit", 1))
    tests_failed = int(data.get("tests_failed", 0))
    ok = (
        tc_rc == 0
        and bundle_rc == 0
        and syntax_rc == 0
        and test_rc == 0
        and tests_failed == 0
    )
    return {
        "status": "PASS" if ok else "FAIL",
        "typecheck_exit": tc_rc,
        "bundle_exit": bundle_rc,
        "bundle_bytes": int(data.get("bundle_bytes", 0)),
        "syntax_exit": syntax_rc,
        "test_exit": test_rc,
        "tests_passed": int(data.get("tests_passed", 0)),
        "tests_failed": tests_failed,
        "ts_files": int(data.get("ts_files", 0)),
        "ts_max_lines": int(data.get("ts_max_lines", 0)),
        "log": log_txt,
    }


def parse_llvm_cov(base: pathlib.Path) -> dict[str, Any]:
    summary_path = find_first(base, "coverage-summary.json")
    full_path = find_first(base, "coverage.json")
    text_path = find_first(base, "coverage.txt")
    summary = read_json(summary_path) if summary_path else None
    full = read_json(full_path) if full_path else None

    totals: dict[str, float] = {}
    files: list[dict[str, Any]] = []

    source = summary or full
    if isinstance(source, dict) and isinstance(source.get("data"), list) and source["data"]:
        entry = source["data"][0]
        raw_totals = entry.get("totals", {})
        for key in ("lines", "functions", "regions"):
            part = raw_totals.get(key, {})
            if isinstance(part, dict) and "percent" in part:
                totals[key] = float(part["percent"])
    if isinstance(full, dict) and isinstance(full.get("data"), list) and full["data"]:
        for f in full["data"][0].get("files", []):
            name = str(f.get("filename", ""))
            if "/src/" not in name and not name.startswith("src/"):
                continue
            short = name.split("/src/", 1)[-1]
            short = f"src/{short}" if not short.startswith("src/") else short
            fsummary = f.get("summary", {})
            lines = fsummary.get("lines", {})
            funcs = fsummary.get("functions", {})
            regs = fsummary.get("regions", {})
            files.append(
                {
                    "file": short,
                    "lines_pct": float(lines.get("percent", 0.0)),
                    "lines_cov": int(lines.get("covered", 0)),
                    "lines_cnt": int(lines.get("count", 0)),
                    "funcs_pct": float(funcs.get("percent", 0.0)),
                    "regs_pct": float(regs.get("percent", 0.0)),
                }
            )
    files.sort(key=lambda x: x["file"])
    status = "MISSING"
    if totals:
        status = "PASS" if totals.get("lines", 0.0) >= 50.0 else "WARN"
    return {
        "status": status,
        "totals": totals,
        "files": files,
        "log": read_text(text_path) if text_path else "",
    }


def parse_fuzz(base: pathlib.Path) -> dict[str, Any]:
    results: list[dict[str, Any]] = []
    status_file = find_first(base, "fuzz-summary.json")
    meta = read_json(status_file) if status_file else None
    logs = sorted(base.rglob("*.log")) if base.exists() else []
    crashes = sorted(
        p for p in (base.rglob("crash-*") if base.exists() else []) if p.is_file()
    )
    timeouts = sorted(
        p for p in (base.rglob("timeout-*") if base.exists() else []) if p.is_file()
    )
    ooms = sorted(
        p for p in (base.rglob("oom-*") if base.exists() else []) if p.is_file()
    )
    total_runs = 0
    total_crashes = len(crashes) + len(timeouts) + len(ooms)

    if isinstance(meta, list):
        for item in meta:
            target = str(item.get("target", "unknown"))
            log_path = base / f"{target}.log"
            if not log_path.is_file():
                found = find_first(base, f"{target}.log")
                log_path = found if found else log_path
            log_txt = read_text(log_path, limit=80_000)
            runs = int(item.get("runs", 0))
            exec_s = int(item.get("exec_per_sec", 0))
            cov = int(item.get("cov", 0))
            exit_code = int(item.get("exit_code", 1))
            if runs == 0:
                m_runs = re.findall(r"#(\d+)\s+DONE\b", log_txt)
                if m_runs:
                    runs = int(m_runs[-1])
            if exec_s == 0:
                m_exec = re.findall(r"exec/s:\s*(\d+)", log_txt)
                if m_exec:
                    exec_s = int(m_exec[-1])
            if cov == 0:
                m_cov = re.findall(r"cov:\s*(\d+)", log_txt)
                if m_cov:
                    cov = int(m_cov[-1])
            total_runs += runs
            results.append(
                {
                    "target": target,
                    "seconds": int(item.get("seconds", 0)),
                    "runs": runs,
                    "exec_s": exec_s,
                    "cov": cov,
                    "exit_code": exit_code,
                    "log": log_txt,
                }
            )
    else:
        for log_path in logs:
            target = log_path.stem
            log_txt = read_text(log_path, limit=80_000)
            m_runs = re.findall(r"#(\d+)\s+DONE\b", log_txt)
            runs = int(m_runs[-1]) if m_runs else 0
            m_exec = re.findall(r"exec/s:\s*(\d+)", log_txt)
            exec_s = int(m_exec[-1]) if m_exec else 0
            m_cov = re.findall(r"cov:\s*(\d+)", log_txt)
            cov = int(m_cov[-1]) if m_cov else 0
            total_runs += runs
            results.append(
                {
                    "target": target,
                    "seconds": 0,
                    "runs": runs,
                    "exec_s": exec_s,
                    "cov": cov,
                    "exit_code": 0,
                    "log": log_txt,
                }
            )

    if not results:
        status = "MISSING"
    elif total_crashes > 0 or any(r["exit_code"] != 0 for r in results):
        status = "FAIL"
    else:
        status = "PASS"

    return {
        "status": status,
        "total_runs": total_runs,
        "total_crashes": total_crashes,
        "crash_files": [str(p.relative_to(base)) for p in crashes + timeouts + ooms],
        "targets": results,
    }


def parse_simple_check(base: pathlib.Path, log_name: str, exit_name: str) -> dict[str, Any]:
    log_path = find_first(base, log_name)
    exit_path = find_first(base, exit_name)
    log_txt = read_text(log_path) if log_path else ""
    exit_code: int | None = None
    if exit_path:
        raw = read_text(exit_path).strip()
        try:
            exit_code = int(raw)
        except ValueError:
            exit_code = 1
    if exit_code is None and not log_txt:
        status = "MISSING"
    elif exit_code == 0:
        status = "PASS"
    else:
        status = "FAIL"

    m_pass = re.search(r"test result:\s*(ok|FAILED)\.\s*(\d+)\s*passed;\s*(\d+)\s*failed", log_txt)
    passed = int(m_pass.group(2)) if m_pass else 0
    failed = int(m_pass.group(3)) if m_pass else 0
    return {
        "status": status,
        "exit_code": exit_code,
        "passed": passed,
        "failed": failed,
        "log": log_txt,
    }


def parse_mutants(base: pathlib.Path) -> dict[str, Any]:
    outcomes_path = find_first(base, "outcomes.json")
    log_path = find_first(base, "mutants.log")
    data = read_json(outcomes_path) if outcomes_path else None
    log_txt = read_text(log_path) if log_path else ""
    if not isinstance(data, dict):
        return {
            "status": "MISSING",
            "total": 0,
            "caught": 0,
            "missed": 0,
            "timeout": 0,
            "unviable": 0,
            "score": None,
            "missed_list": [],
            "timeout_list": [],
            "log": log_txt,
        }

    caught = int(data.get("caught", 0))
    missed = int(data.get("missed", 0))
    timeout = int(data.get("timeout", 0))
    unviable = int(data.get("unviable", 0))
    total = int(data.get("total_mutants", caught + missed + timeout + unviable))
    missed_list: list[dict[str, str]] = []
    timeout_list: list[dict[str, str]] = []

    for item in data.get("outcomes", []):
        if not isinstance(item, dict):
            continue
        summary = str(item.get("summary", ""))
        scenario = item.get("scenario", {})
        if not isinstance(scenario, dict):
            continue
        mutant = scenario.get("Mutant", {})
        if not isinstance(mutant, dict):
            continue
        span = mutant.get("span", {})
        start = span.get("start", {}) if isinstance(span, dict) else {}
        loc = f"{mutant.get('file', '?')}:{start.get('line', '?')}"
        func = mutant.get("function", {})
        fn_name = str(func.get("function_name", "?")) if isinstance(func, dict) else "?"
        repl = str(mutant.get("replacement", ""))
        entry = {"loc": loc, "fn": fn_name, "replacement": repl}
        if summary == "MissedMutant":
            missed_list.append(entry)
        elif summary == "Timeout":
            timeout_list.append(entry)

    denom = caught + missed + timeout
    score = (caught / denom * 100.0) if denom > 0 else None
    if denom == 0:
        status = "WARN"
    elif missed == 0 and timeout == 0:
        status = "PASS"
    else:
        status = "WARN"

    return {
        "status": status,
        "total": total,
        "caught": caught,
        "missed": missed,
        "timeout": timeout,
        "unviable": unviable,
        "score": score,
        "missed_list": missed_list,
        "timeout_list": timeout_list,
        "log": log_txt,
    }


def render_bar(pct: float) -> str:
    clamped = max(0.0, min(100.0, pct))
    return (
        f'<div class="bar"><div class="bar-fill" style="width:{clamped:.1f}%"></div></div>'
        f'<span class="mono">{clamped:.1f}%</span>'
    )


def build_html(
    repo: str,
    sha: str,
    run_url: str,
    ui_qa: dict[str, Any],
    cov: dict[str, Any],
    fuzz: dict[str, Any],
    asan: dict[str, Any],
    mutants: dict[str, Any],
    miri: dict[str, Any],
) -> tuple[str, str]:
    statuses = [
        ui_qa["status"],
        cov["status"],
        fuzz["status"],
        asan["status"],
        mutants["status"],
        miri["status"],
    ]
    if "FAIL" in statuses:
        overall = "FAIL"
    elif "MISSING" in statuses or "WARN" in statuses:
        overall = "WARN"
    else:
        overall = "PASS"

    now = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    bundle_kb = f"{ui_qa['bundle_bytes'] / 1024.0:.1f} KB" if ui_qa["bundle_bytes"] else "n/a"
    line_cov = f"{cov['totals']['lines']:.1f}%" if "lines" in cov["totals"] else "n/a"
    func_cov = f"{cov['totals']['functions']:.1f}%" if "functions" in cov["totals"] else "n/a"
    reg_cov = f"{cov['totals']['regions']:.1f}%" if "regions" in cov["totals"] else "n/a"
    mut_score = f"{mutants['score']:.1f}%" if mutants["score"] is not None else "n/a"

    cov_rows = "".join(
        f"<tr><td class='mono'>{esc(f['file'])}</td>"
        f"<td class='bar-cell'>{render_bar(f['lines_pct'])}</td>"
        f"<td class='mono'>{f['lines_cov']}/{f['lines_cnt']}</td>"
        f"<td class='mono'>{f['funcs_pct']:.1f}%</td>"
        f"<td class='mono'>{f['regs_pct']:.1f}%</td></tr>"
        for f in cov["files"]
    ) or "<tr><td colspan='5' class='muted'>No per-file coverage data available.</td></tr>"

    fuzz_rows = "".join(
        f"<tr><td class='mono'>{esc(t['target'])}</td>"
        f"<td class='mono'>{t['seconds']}s</td>"
        f"<td class='mono'>{t['runs']:,}</td>"
        f"<td class='mono'>{t['exec_s']:,}</td>"
        f"<td class='mono'>{t['cov']:,}</td>"
        f"<td>{badge('PASS' if t['exit_code'] == 0 else 'FAIL')}</td></tr>"
        for t in fuzz["targets"]
    ) or "<tr><td colspan='6' class='muted'>No fuzz logs available.</td></tr>"

    fuzz_logs = "".join(
        f"<details><summary>{esc(t['target'])} log</summary><pre>{esc(t['log'] or '(empty)')}</pre></details>"
        for t in fuzz["targets"]
    )
    crash_block = (
        "<p class='fail-text'>Artifacts: "
        + ", ".join(f"<code>{esc(c)}</code>" for c in fuzz["crash_files"])
        + "</p>"
        if fuzz["crash_files"]
        else "<p class='muted'>No crash, timeout, or OOM artifacts recorded.</p>"
    )

    missed_rows = "".join(
        f"<tr><td class='mono'>{esc(m['loc'])}</td>"
        f"<td class='mono'>{esc(m['fn'])}</td>"
        f"<td class='mono'>{esc(m['replacement'])}</td></tr>"
        for m in mutants["missed_list"]
    ) or "<tr><td colspan='3' class='muted'>No missed mutants.</td></tr>"

    timeout_rows = "".join(
        f"<tr><td class='mono'>{esc(m['loc'])}</td>"
        f"<td class='mono'>{esc(m['fn'])}</td>"
        f"<td class='mono'>{esc(m['replacement'])}</td></tr>"
        for m in mutants["timeout_list"]
    )

    run_link = (
        f'<a href="{esc(run_url)}">{esc(run_url)}</a>'
        if run_url
        else '<span class="muted">local</span>'
    )

    page = f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>KaltVox Nightly QA Report — {esc(sha[:8] if sha else 'local')}</title>
<style>
  :root {{
    --bg: #1e1a16;
    --panel: #2a241e;
    --panel-alt: #342c24;
    --border: #120e0b;
    --border-soft: #4a3f33;
    --text: #f3e6d0;
    --muted: #b8a68c;
    --accent: #ff9f1c;
    --pass: #5cb85c;
    --warn: #f0ad4e;
    --fail: #d9534f;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    padding: 24px;
    background: var(--bg);
    color: var(--text);
    font-family: ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
    line-height: 1.45;
  }}
  .wrap {{ max-width: 1200px; margin: 0 auto; }}
  header {{
    background: var(--panel);
    border: 2px solid var(--border);
    padding: 18px 22px;
    margin-bottom: 18px;
  }}
  header h1 {{
    margin: 0 0 8px 0;
    color: var(--accent);
    font-size: 24px;
    letter-spacing: 0.4px;
  }}
  .meta {{
    display: flex;
    flex-wrap: wrap;
    gap: 14px 24px;
    font-size: 13px;
    color: var(--muted);
  }}
  a {{ color: var(--accent); }}
  .cards {{
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 12px;
    margin-bottom: 18px;
  }}
  .card {{
    background: var(--panel);
    border: 2px solid var(--border);
    padding: 14px 16px;
  }}
  .card h2 {{
    margin: 0 0 8px 0;
    font-size: 13px;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    color: var(--muted);
    display: flex;
    justify-content: space-between;
    align-items: center;
  }}
  .metric {{
    font-size: 24px;
    font-weight: 700;
    color: var(--text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }}
  .sub {{ font-size: 12px; color: var(--muted); margin-top: 4px; }}
  section {{
    background: var(--panel);
    border: 2px solid var(--border);
    padding: 16px 20px;
    margin-bottom: 16px;
  }}
  section h2 {{
    margin: 0 0 12px 0;
    font-size: 16px;
    color: var(--accent);
    border-bottom: 1px solid var(--border-soft);
    padding-bottom: 6px;
    display: flex;
    justify-content: space-between;
    align-items: center;
  }}
  table {{
    width: 100%;
    border-collapse: collapse;
    margin-bottom: 10px;
    font-size: 13px;
  }}
  th, td {{
    border: 1px solid var(--border-soft);
    padding: 6px 10px;
    text-align: left;
  }}
  th {{ background: var(--panel-alt); color: var(--accent); }}
  .mono {{ font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }}
  .muted {{ color: var(--muted); }}
  .fail-text {{ color: #ff8a86; }}
  .badge {{
    display: inline-block;
    padding: 2px 8px;
    font-size: 11px;
    font-weight: 700;
    border: 1px solid var(--border);
    color: #16120e;
  }}
  .badge-pass {{ background: var(--pass); }}
  .badge-warn {{ background: var(--warn); }}
  .badge-fail {{ background: var(--fail); color: #fff; }}
  .bar-cell {{ min-width: 180px; }}
  .bar {{
    display: inline-block;
    width: 110px;
    height: 10px;
    background: #16120e;
    border: 1px solid var(--border-soft);
    vertical-align: middle;
    margin-right: 8px;
  }}
  .bar-fill {{ height: 100%; background: var(--accent); }}
  details {{ margin-top: 8px; }}
  summary {{ cursor: pointer; color: var(--accent); font-size: 13px; padding: 4px 0; }}
  pre {{
    background: #16120e;
    border: 1px solid var(--border-soft);
    padding: 10px;
    overflow-x: auto;
    max-height: 420px;
    font-size: 12px;
    color: var(--text);
  }}
  footer {{
    color: var(--muted);
    font-size: 12px;
    margin-top: 18px;
    text-align: center;
  }}
</style>
</head>
<body>
<div class="wrap">
  <header>
    <h1>KaltVox Nightly QA Report {badge(overall)}</h1>
    <div class="meta">
      <span><strong>Repository:</strong> {esc(repo or 'BlucherSKK/KaltVox')}</span>
      <span><strong>Commit:</strong> <span class="mono">{esc(sha or 'unknown')}</span></span>
      <span><strong>Generated:</strong> {esc(now)}</span>
      <span><strong>Run:</strong> {run_link}</span>
    </div>
  </header>

  <div class="cards">
    <div class="card">
      <h2>TypeScript UI {badge(ui_qa['status'])}</h2>
      <div class="metric">{ui_qa['tests_passed']} passed</div>
      <div class="sub">Bundle {esc(bundle_kb)} &middot; {ui_qa['ts_files']} files (max {ui_qa['ts_max_lines']} lines)</div>
    </div>
    <div class="card">
      <h2>llvm-cov {badge(cov['status'])}</h2>
      <div class="metric">{esc(line_cov)}</div>
      <div class="sub">Lines &middot; Funcs {esc(func_cov)} &middot; Regions {esc(reg_cov)}</div>
    </div>
    <div class="card">
      <h2>cargo-fuzz {badge(fuzz['status'])}</h2>
      <div class="metric">{fuzz['total_crashes']} crashes</div>
      <div class="sub">{fuzz['total_runs']:,} total iterations across {len(fuzz['targets'])} targets</div>
    </div>
    <div class="card">
      <h2>ASan / LSan {badge(asan['status'])}</h2>
      <div class="metric">{asan['passed']} passed</div>
      <div class="sub">{asan['failed']} failed &middot; exit={esc(asan['exit_code'])}</div>
    </div>
    <div class="card">
      <h2>cargo-mutants {badge(mutants['status'])}</h2>
      <div class="metric">{esc(mut_score)}</div>
      <div class="sub">{mutants['caught']} caught &middot; {mutants['missed']} missed &middot; {mutants['timeout']} timeout</div>
    </div>
    <div class="card">
      <h2>Miri {badge(miri['status'])}</h2>
      <div class="metric">{miri['passed']} passed</div>
      <div class="sub">{miri['failed']} failed &middot; exit={esc(miri['exit_code'])}</div>
    </div>
  </div>

  <section>
    <h2>1. TypeScript UI &amp; esbuild Bundle {badge(ui_qa['status'])}</h2>
    <table>
      <thead><tr><th>Check</th><th>Details</th><th>Status</th></tr></thead>
      <tbody>
        <tr><td class='mono'>tsc --noEmit</td><td><code>ui/tsconfig.json</code> &amp; <code>ui/tsconfig.test.json</code></td><td>{badge('PASS' if ui_qa['typecheck_exit'] == 0 else ('MISSING' if ui_qa['typecheck_exit'] is None else 'FAIL'))}</td></tr>
        <tr><td class='mono'>esbuild bundle</td><td>Minified <code>ui/dist/ui.js</code> ({esc(bundle_kb)})</td><td>{badge('PASS' if ui_qa['bundle_exit'] == 0 else ('MISSING' if ui_qa['bundle_exit'] is None else 'FAIL'))}</td></tr>
        <tr><td class='mono'>node --check</td><td>Syntax validation of minified <code>ui/dist/ui.js</code></td><td>{badge('PASS' if ui_qa['syntax_exit'] == 0 else ('MISSING' if ui_qa['syntax_exit'] is None else 'FAIL'))}</td></tr>
        <tr><td class='mono'>node --test</td><td>{ui_qa['tests_passed']} passed, {ui_qa['tests_failed']} failed</td><td>{badge('PASS' if ui_qa['test_exit'] == 0 and ui_qa['tests_failed'] == 0 else ('MISSING' if ui_qa['test_exit'] is None else 'FAIL'))}</td></tr>
        <tr><td class='mono'>Pagination</td><td>{ui_qa['ts_files']} TypeScript source files under <code>ui/src</code> (max {ui_qa['ts_max_lines']} lines)</td><td>{badge('PASS' if ui_qa['ts_files'] > 0 else 'MISSING')}</td></tr>
      </tbody>
    </table>
    <details><summary>TypeScript UI QA log</summary><pre>{esc(ui_qa['log'] or '(no log)')}</pre></details>
  </section>

  <section>
    <h2>2. Code Coverage (cargo-llvm-cov) {badge(cov['status'])}</h2>
    <table>
      <thead><tr><th>File</th><th>Line Coverage</th><th>Lines</th><th>Functions</th><th>Regions</th></tr></thead>
      <tbody>{cov_rows}</tbody>
    </table>
    <details><summary>Raw coverage summary output</summary><pre>{esc(cov['log'] or '(no log)')}</pre></details>
  </section>

  <section>
    <h2>3. Fuzzing (cargo-fuzz / libFuzzer) {badge(fuzz['status'])}</h2>
    <table>
      <thead><tr><th>Target</th><th>Duration</th><th>Iterations</th><th>Exec/s</th><th>Cov</th><th>Status</th></tr></thead>
      <tbody>{fuzz_rows}</tbody>
    </table>
    {crash_block}
    {fuzz_logs}
  </section>

  <section>
    <h2>4. AddressSanitizer &amp; LeakSanitizer {badge(asan['status'])}</h2>
    <p class="muted">Tests executed under <code>-Z sanitizer=address</code> with <code>LSAN_OPTIONS=suppressions=scripts/lsan.supp</code> (system audio, GTK/GLib, and WebKitGTK libraries excluded from leak reports).</p>
    <details><summary>ASan / LSan log</summary><pre>{esc(asan['log'] or '(no log)')}</pre></details>
  </section>

  <section>
    <h2>5. Mutation Testing (cargo-mutants) {badge(mutants['status'])}</h2>
    <p class="muted">Scoped to core Rust modules: <code>src/audio.rs</code>, <code>src/config.rs</code>, <code>src/icon.rs</code>, <code>src/library.rs</code>, <code>src/player.rs</code>, <code>src/store.rs</code>.</p>
    <p class="sub">Total: {mutants['total']} &middot; Caught: {mutants['caught']} &middot; Missed: {mutants['missed']} &middot; Timeout: {mutants['timeout']} &middot; Unviable: {mutants['unviable']}</p>
    <table>
      <thead><tr><th>Location</th><th>Function</th><th>Missed Replacement</th></tr></thead>
      <tbody>{missed_rows}</tbody>
    </table>
    {"<table><thead><tr><th>Location</th><th>Function</th><th>Timeout Replacement</th></tr></thead><tbody>" + timeout_rows + "</tbody></table>" if timeout_rows else ""}
    <details><summary>cargo-mutants log</summary><pre>{esc(mutants['log'] or '(no log)')}</pre></details>
  </section>

  <section>
    <h2>6. Miri (Undefined Behavior Check) {badge(miri['status'])}</h2>
    <p class="muted">Pure-Rust unit tests checked under Miri (<code>-Zmiri-disable-isolation</code>): <code>config::tests</code>, <code>audio::tests</code>, <code>backend::tests</code>, <code>library::tests::m3u_roundtrip</code>, <code>library::tests::new_playlist</code>, <code>library::tests::delete_playlist</code>, <code>player::tests::lru_map_evicts_least_recently_used</code>.</p>
    <p class="muted">Excluded (native FFI / OS threads / audio hardware / DB file locks): <code>store::tests</code> (<code>redb</code> file-locking &amp; background workers), <code>library::tests::tiff_cover*</code>/<code>cover_fallback*</code>/<code>corrupt_embedded*</code>/<code>sibling_audio_cover*</code>, <code>player::tests</code> (rodio/ALSA &amp; <code>redb</code>), Tauri/GTK runtime glue.</p>
    <details><summary>Miri log</summary><pre>{esc(miri['log'] or '(no log)')}</pre></details>
  </section>

  <footer>Generated automatically by KaltVox Nightly QA workflow &middot; GNU GPLv3</footer>
</div>
</body>
</html>
"""

    summary_md = (
        f"## KaltVox Nightly QA Report ({overall})\n\n"
        f"| Check | Status | Key Metric |\n"
        f"| --- | --- | --- |\n"
        f"| `TypeScript UI` | {ui_qa['status']} | {ui_qa['tests_passed']} passed, {ui_qa['tests_failed']} failed, bundle {bundle_kb}, {ui_qa['ts_files']} files |\n"
        f"| `llvm-cov` | {cov['status']} | Lines: {line_cov}, Funcs: {func_cov}, Regions: {reg_cov} |\n"
        f"| `cargo-fuzz` | {fuzz['status']} | {fuzz['total_crashes']} crashes, {fuzz['total_runs']:,} iterations |\n"
        f"| `ASan / LSan` | {asan['status']} | {asan['passed']} passed, {asan['failed']} failed (exit={asan['exit_code']}) |\n"
        f"| `cargo-mutants` | {mutants['status']} | Score: {mut_score} ({mutants['caught']} caught / {mutants['missed']} missed / {mutants['timeout']} timeout) |\n"
        f"| `Miri` | {miri['status']} | {miri['passed']} passed, {miri['failed']} failed (exit={miri['exit_code']}) |\n"
    )
    return page, summary_md


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate single-file KaltVox QA HTML report")
    parser.add_argument("--input-dir", required=True, type=pathlib.Path)
    parser.add_argument("--output", required=True, type=pathlib.Path)
    parser.add_argument("--summary-md", type=pathlib.Path)
    parser.add_argument("--repo", default="")
    parser.add_argument("--sha", default="")
    parser.add_argument("--run-url", default="")
    args = parser.parse_args()

    inp = args.input_dir
    ui_qa = parse_ui_qa(inp / "ui-qa" if (inp / "ui-qa").exists() else inp)
    cov = parse_llvm_cov(inp / "llvm-cov" if (inp / "llvm-cov").exists() else inp)
    fuzz = parse_fuzz(inp / "cargo-fuzz" if (inp / "cargo-fuzz").exists() else inp)
    asan = parse_simple_check(
        inp / "asan-lsan" if (inp / "asan-lsan").exists() else inp,
        "asan-lsan.log",
        "asan-lsan.exit",
    )
    mutants = parse_mutants(inp / "cargo-mutants" if (inp / "cargo-mutants").exists() else inp)
    miri = parse_simple_check(
        inp / "miri" if (inp / "miri").exists() else inp,
        "miri.log",
        "miri.exit",
    )

    page, summary_md = build_html(
        args.repo, args.sha, args.run_url, ui_qa, cov, fuzz, asan, mutants, miri
    )
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(page, encoding="utf-8")
    if args.summary_md:
        args.summary_md.parent.mkdir(parents=True, exist_ok=True)
        args.summary_md.write_text(summary_md, encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
