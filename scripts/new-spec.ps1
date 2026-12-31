#requires -Version 7.0
param(
    [Parameter(Mandatory)]
    [string]$Slug
)

$ErrorActionPreference = 'Stop'
if ($Slug -cnotmatch '\A[a-z0-9]+(?:-[a-z0-9]+)*\z') {
    throw 'Use lowercase ASCII words or numbers separated by single hyphens.'
}

$root = Split-Path -Parent $PSScriptRoot
$id = (Get-Date -Format 'yyyyMMdd-HHmmss') + '-' + $Slug
$folder = Join-Path $root "specs/$id"
if (Test-Path -LiteralPath $folder) {
    throw "Spec already exists: $folder"
}

$documents = @{}
foreach ($name in 'spec', 'plan', 'tasks') {
    $template = Get-Content -Raw -LiteralPath (Join-Path $root ".specify/templates/$name-template.md")
    $documents[$name] = $template.Replace('{{id}}', $id).Replace('{{slug}}', $Slug)
}

New-Item -ItemType Directory -Path $folder | Out-Null
foreach ($name in $documents.Keys) {
    Set-Content -LiteralPath (Join-Path $folder "$name.md") -Value $documents[$name] -NoNewline -Encoding utf8
}
Write-Output $folder
