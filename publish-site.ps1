# Copies the latest installer into site\ and deploys the website to Vercel (same flow as Lumi).
#   powershell -ExecutionPolicy Bypass -File publish-site.ps1            production deploy
#   powershell -ExecutionPolicy Bypass -File publish-site.ps1 -Preview   preview deploy only
#   powershell -ExecutionPolicy Bypass -File publish-site.ps1 -NoDeploy  just copy the files
# Run build.ps1 first so dist\WispSetup.exe is current.
param([switch]$Preview, [switch]$NoDeploy)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$site = "$here\site"

if (-not (Test-Path "$here\dist\WispSetup.exe")) { throw "dist\WispSetup.exe not found. Run build.ps1 first." }
New-Item -ItemType Directory -Force "$site\download" | Out-Null
Copy-Item "$here\dist\WispSetup.exe" "$site\download\WispSetup.exe" -Force
Write-Host "Copied WispSetup.exe into site\download"

if ($NoDeploy) { return }
Push-Location $site
try {
    if ($Preview) { vercel deploy --yes } else { vercel deploy --prod --yes }
    if ($LASTEXITCODE -ne 0) { throw "Vercel deploy failed" }
}
finally { Pop-Location }
