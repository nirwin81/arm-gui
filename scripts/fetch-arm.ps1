# Builds the pinned version of arm (scripts/arm-version.txt) into .\bundle\bin.
# See fetch-arm.sh.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
$tag = (Get-Content scripts/arm-version.txt -Raw).Trim()
Write-Host "Building arm $tag ..."
cargo install --locked --force --git https://github.com/nirwin81/arm --tag $tag --root bundle @args arm
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Invoke-WebRequest "https://raw.githubusercontent.com/nirwin81/arm/$tag/LICENSE" -OutFile bundle/ARM-LICENSE.txt
"arm $tag`nSource code: https://github.com/nirwin81/arm/tree/$tag" | Out-File -Encoding utf8 bundle/ARM-SOURCE.txt
& bundle/bin/arm.exe -V
