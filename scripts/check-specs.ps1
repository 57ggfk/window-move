#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$idPattern = '(?<stamp>[0-9]{8}-[0-9]{6})-[a-z0-9]+(?:-[a-z0-9]+)*'

function Assert-Name([string]$Name, [string]$Suffix) {
    if ($Name -cnotmatch "\A$idPattern$Suffix\z") {
        throw "Invalid name: $Name"
    }
    [void][datetime]::ParseExact($Matches.stamp, 'yyyyMMdd-HHmmss', [cultureinfo]::InvariantCulture)
}

function Assert-Document([string]$Path) {
    $content = Get-Content -LiteralPath $Path -Raw
    if ([string]::IsNullOrWhiteSpace($content)) { throw "Empty document: $Path" }
    if ($content -match '\{\{(id|slug)\}\}') { throw "Unexpanded template: $Path" }
}

$config = Get-Content -Raw -LiteralPath (Join-Path $root '.specify/init-options.json') | ConvertFrom-Json
if ($config.feature_numbering -ne 'timestamp') { throw 'Expected timestamp numbering.' }
Assert-Document (Join-Path $root '.specify/memory/constitution.md')

foreach ($name in 'spec', 'plan', 'tasks') {
    $template = Get-Content -Raw -LiteralPath (Join-Path $root ".specify/templates/$name-template.md")
    if (!$template -or !$template.Contains('{{id}}') -or !$template.Contains('{{slug}}')) {
        throw "Invalid template: $name"
    }
}
$tasksTemplate = Get-Content -Raw -LiteralPath (Join-Path $root '.specify/templates/tasks-template.md')
if ($tasksTemplate -notmatch '(?m)^- \[ \] T[0-9]+ ') {
    throw 'Tasks template must contain a T-numbered checklist item.'
}

$specs = @(Get-ChildItem -LiteralPath (Join-Path $root 'specs') -Directory)
foreach ($folder in $specs) {
    Assert-Name $folder.Name ''
    foreach ($name in 'spec', 'plan', 'tasks') {
        Assert-Document (Join-Path $folder.FullName "$name.md")
    }
    $tasks = Get-Content -LiteralPath (Join-Path $folder.FullName 'tasks.md') -Raw
    if ($tasks -notmatch '(?m)^\s*- \[[ xX]\]\s+\S') {
        throw "No checklist tasks in $folder"
    }
}

$fragments = @(Get-ChildItem -LiteralPath (Join-Path $root 'changelog.d') -File |
    Where-Object Name -ne 'README.md')
foreach ($file in $fragments) {
    Assert-Name $file.Name '\.(added|changed|fixed)\.md'
    $lines = @(Get-Content -LiteralPath $file.FullName | Where-Object { $_.Trim() })
    if ($lines.Count -ne 2 -or $lines[0] -notmatch '[\u3400-\u9fff]' -or $lines[1] -notmatch '[A-Za-z]') {
        throw "Expected Chinese then English in $file"
    }
}
Write-Output "Checked $($specs.Count) specs and $($fragments.Count) changelog fragments."
