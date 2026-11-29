# 提交前门禁 —— 与 .github/workflows/ci.yml 跑同一套步骤
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File tools/check.ps1            # fmt + clippy + test
#   powershell -ExecutionPolicy Bypass -File tools/check.ps1 -SkipTests # 只查格式与 lint
#   powershell -ExecutionPolicy Bypass -File tools/check.ps1 -Cases     # 额外跑 9 条录音回归（需本机音频）
#
# 为什么需要它：HEAD 曾在 `format!` 里写了 `{:.1f}`，编译直接失败，
# 但连续 3 个提交没人发现（没有门禁）。见 ADR-0008 D45。

param(
    [switch]$SkipTests,
    [switch]$Cases
)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
Push-Location $repo
try {
    # 原生 DLL 在 .cache 里，跑二进制（以及未来的集成测试）时需要它在 PATH 上
    $libDir = Join-Path $repo ".cache\sherpa\lib"
    if (Test-Path $libDir) { $env:PATH = "$libDir;$env:PATH" }

    function Invoke-Step([string]$Name, [scriptblock]$Body) {
        Write-Host "== $Name" -ForegroundColor Cyan
        & $Body
        if ($LASTEXITCODE -ne 0) {
            throw "$Name 失败（退出码 $LASTEXITCODE）"
        }
    }

    Invoke-Step "cargo fmt --all -- --check" { cargo fmt --all -- --check }
    Invoke-Step "cargo clippy --all-targets -- -D warnings" {
        cargo clippy --all-targets --release -- -D warnings
    }
    # D13：拼音表是生成物（pypinyin 派生），必须与生成脚本一致。
    # 没装 python/pypinyin 时只提示、不阻断——CI 不装 Python 依赖也能绿。
    $py = Get-Command python -ErrorAction SilentlyContinue
    # B0：ADR-0008 债务登记必须完整（D01–D69 各出现一次）。只用标准库，不依赖 pypinyin。
    if ($py) {
        Invoke-Step "python tools/check_debt_register.py" {
            python tools/check_debt_register.py
        }
    }
    else {
        Write-Host "== 跳过债务表校验（缺 python）" -ForegroundColor Yellow
    }
    # B5c：合成音频 fixture 必须与生成脚本一致（防二进制漂移）；无第三方依赖。
    if ($py) {
        Invoke-Step "python tools/gen_fixtures.py --check" {
            python tools/gen_fixtures.py --check
        }
    }
    else {
        Write-Host "== 跳过音频 fixture 校验（缺 python）" -ForegroundColor Yellow
    }
    if ($py) {
        & python -c "import pypinyin" 2>$null | Out-Null
        if ($LASTEXITCODE -eq 0) {
            Invoke-Step "python tools/gen_pinyin_table.py --check" {
                python tools/gen_pinyin_table.py --check
            }
        }
        else {
            Write-Host "== 跳过拼音表校验（缺 pypinyin：pip install pypinyin）" -ForegroundColor Yellow
        }
    }
    # 桥接扩展（pi-extensions）的离线测试：假 MCP 服务，不需要 pi 或模型。
    $node = Get-Command node -ErrorAction SilentlyContinue
    if ($node) {
        Invoke-Step "node --test（pi-extensions/mcp-skills）" {
            node --test pi-extensions/mcp-skills/test/bridge.test.mjs pi-extensions/mcp-skills/test/http.test.mjs
        }
    }
    else {
        Write-Host "== 跳过 pi-extensions 测试（缺 node）" -ForegroundColor Yellow
    }

    # R2: 技能的"内容"变了，metadata.version 必须一起变。
    # 版本语义：version = 内容版本；serviceVersion = 兼容区间（改它不要求升 version）。
    # 只看待推送范围（@{u}..工作区），避免把历史提交反复拿出来判。无上游时跳过。
    git rev-parse --abbrev-ref "@{u}" 2>$null | Out-Null
    if ($LASTEXITCODE -eq 0) {
        $changedFiles = @(git diff --name-only "@{u}" -- skills)
        if ($changedFiles.Count -gt 0) {
            $skillDiffs = @(git diff --unified=0 "@{u}" -- "skills/*/SKILL.md")
            $contentLines = @($skillDiffs | Where-Object {
                ($_ -match '^[+-]') -and ($_ -notmatch '^(\+\+\+|---)') -and ($_ -notmatch '^[+-]\s+(version|serviceVersion):')
            })
            $nonManifest = @($changedFiles | Where-Object { $_ -notlike '*SKILL.md' })
            $contentChanged = ($contentLines.Count -gt 0) -or ($nonManifest.Count -gt 0)
            $versionBump = @($skillDiffs | Where-Object { $_ -match '^[+-]\s+version:' }).Count -gt 0
            if ($contentChanged -and -not $versionBump) {
                throw "R2 failed: skill content changed but metadata.version did not (bump the skill content version)"
            }
        }
    }
    else {
        Write-Host "== skip R2 (no upstream branch)" -ForegroundColor Yellow
    }
    if (-not $SkipTests) {
        Invoke-Step "cargo test" { cargo test --release }
    }

    if ($Cases) {
        $casesDir = if ($env:VOICE_CASES_DIR) { $env:VOICE_CASES_DIR } else { "D:/voice_data/cases_audio" }
        if (-not (Test-Path $casesDir)) {
            throw "-Cases 需要录音回归音频：请设置 VOICE_CASES_DIR 或准备 $casesDir"
        }
        $env:VOICE_CASES_DIR = $casesDir
        Invoke-Step "voice-cli cases（录音回归）" {
            cargo run --release -p voice-cli -- cases
        }
    }

    Write-Host "门禁通过 ✅" -ForegroundColor Green
}
finally {
    Pop-Location
}
