#!/usr/bin/env python3
"""ADR-0008 债务登记完整性校验（B0）。

规则与 `docs/adr/0008-technical-debt.md` §十“维护约定”一致：

- 只检查**登记章节**：从 `## 一、` 到 `## 八、`（不含）；
- 每条 `| Dxx |`（也接受 `| **Dxx** |`）必须**出现且仅出现一次**；
- 期望范围取自文件头状态行的 `D01–DNN`，读不到时用 `--max`（默认 69）；
- 映射表（§11）与状态更新表（§八 之后）不参与计数；
- 围栏代码块内不计数。

退出码：0 通过；1 失败；2 用法/文件错误。
"""

from __future__ import annotations

import argparse
import re
import sys
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FILE = REPO_ROOT / "docs" / "adr" / "0008-technical-debt.md"

ROW_RE = re.compile(r"^\|\s*(?:\*\*)?D(\d{1,3})(?:\*\*)?\s*\|")
RANGE_RE = re.compile(r"debt-register:\s*D01\s*[–-]\s*D(\d{1,3})", re.IGNORECASE)


@dataclass
class Report:
    expected_max: int
    rows: list[tuple[int, int]]  # (line_no, id)
    source: str

    @property
    def counts(self) -> Counter[int]:
        return Counter(i for _, i in self.rows)

    @property
    def missing(self) -> list[int]:
        have = set(self.counts)
        return [i for i in range(1, self.expected_max + 1) if i not in have]

    @property
    def duplicates(self) -> dict[int, list[int]]:
        lines: dict[int, list[int]] = {}
        for line_no, i in self.rows:
            lines.setdefault(i, []).append(line_no)
        return {i: ls for i, ls in lines.items() if len(ls) > 1}

    @property
    def out_of_range(self) -> list[tuple[int, int]]:
        return [(n, i) for n, i in self.rows if i > self.expected_max or i < 1]

    @property
    def ok(self) -> bool:
        return not self.missing and not self.duplicates and not self.out_of_range


def scan(text: str, expected_max: int | None = None, source: str = "<text>") -> Report:
    lines = text.splitlines()

    # 期望范围：优先取状态行的 D01–DNN
    if expected_max is None:
        head = "\n".join(lines[:40])
        m = RANGE_RE.search(head)
        expected_max = int(m.group(1)) if m else 69

    start = next((i for i, l in enumerate(lines) if l.startswith("## 一、")), None)
    end = next((i for i, l in enumerate(lines) if l.startswith("## 八、")), None)
    if start is None or end is None or end <= start:
        raise ValueError("找不到登记章节边界：需要 `## 一、` 与 `## 八、`")

    rows: list[tuple[int, int]] = []
    in_fence = False
    for idx in range(start, end):
        line = lines[idx]
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        m = ROW_RE.match(line)
        if m:
            rows.append((idx + 1, int(m.group(1))))

    return Report(expected_max=expected_max, rows=rows, source=source)


def format_report(r: Report) -> str:
    total = r.expected_max
    good = total - len(r.missing)
    out = [f"debt register: {good}/{total} unique (D01-D{total:02d}) [{r.source}]"]
    if r.missing:
        out.append("  missing: " + ", ".join(f"D{i:02d}" for i in r.missing))
    if r.duplicates:
        out.append(
            "  duplicate: "
            + ", ".join(
                f"D{i:02d}@lines{ls}" for i, ls in sorted(r.duplicates.items())
            )
        )
    if r.out_of_range:
        out.append(
            "  out-of-range: "
            + ", ".join(f"D{i:02d}@line{n}" for n, i in r.out_of_range)
        )
    out.append("OK" if r.ok else "FAIL")
    return "\n".join(out)


def selftest() -> int:
    good = """# t
<!-- debt-register: D01-D04 -->
- 状态：D01–D04
## 一、x
| ID | x |
| D01 | a |
| **D02** | b |
## 八、y
| D03 | dup not counted |
"""
    r = scan(good, expected_max=None, source="selftest-good")
    assert r.expected_max == 4, r.expected_max
    assert r.missing == [3, 4], r.missing
    assert not r.duplicates

    missing = good.replace("| D01 | a |\n", "")
    r = scan(missing, source="selftest-missing")
    assert 1 in r.missing and not r.ok

    dup = good.replace("| D01 | a |\n", "| D01 | a |\n| D01 | a2 |\n")
    r = scan(dup, source="selftest-dup")
    assert r.counts[1] == 2 and r.duplicates.get(1), r.duplicates

    fence = """## 一、x
```
| D01 | not counted |
```
| D02 | counted |
## 八、y
"""
    r = scan(fence, expected_max=2, source="selftest-fence")
    assert r.counts == Counter({2: 1}), r.counts

    print("selftest: 5/5 OK")
    return 0


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description="校验 ADR-0008 债务编号完整性")
    ap.add_argument("--file", type=Path, default=DEFAULT_FILE)
    ap.add_argument("--max", type=int, default=None, help="期望最大编号（默认读文件头）")
    ap.add_argument("--selftest", action="store_true", help="运行内置自测")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    try:
        text = args.file.read_text(encoding="utf-8")
    except OSError as e:
        print(f"ERROR: 读不到 {args.file}: {e}", file=sys.stderr)
        return 2

    try:
        report = scan(text, expected_max=args.max, source=str(args.file.relative_to(REPO_ROOT)))
    except ValueError as e:
        print(f"ERROR: {e}", file=sys.stderr)
        return 2

    print(format_report(report))
    return 0 if report.ok else 1


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
