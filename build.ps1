# Builds Wisp into dist\:
#   wisp.exe       the widget engine (Rust, cargo)
#   WispHub.exe    the control centre (C#, WPF) - compiled with the C# compiler that ships with Windows
#   WispSetup.exe  the installer, carrying both plus the guides
# Run:  powershell -ExecutionPolicy Bypass -File build.ps1
#
# Signing (optional, same as Lumi): Smart App Control only runs unknown programs signed with a
# certificate from a trusted authority. All three exes are signed with signtool when one of these is set:
#   signing.json next to this script     Azure Trusted Signing / Artifact Signing (copy signing.example.json)
#   -Pfx <file.pfx> [-PfxPassword <pw>]  a certificate file
#   -Thumbprint <hex>                    a certificate in your Windows certificate store
param([string]$Pfx, [string]$PfxPassword, [string]$Thumbprint)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$fw = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
$wpf = "$fw\WPF"
$dist = "$here\dist"
New-Item -ItemType Directory -Force $dist | Out-Null

# ---- Icon: the Wisp orb (blue to violet, soft highlight) on a dark rounded square ----
Add-Type -AssemblyName System.Drawing
function New-RoundRect([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $r * 2
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    return $p
}
function New-IconPng([int]$s) {
    $bmp = New-Object System.Drawing.Bitmap $s, $s
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $bg = New-RoundRect 0 0 $s $s ($s * 0.24)
    $grad = New-Object System.Drawing.Drawing2D.LinearGradientBrush (New-Object System.Drawing.Point 0, 0), (New-Object System.Drawing.Point 0, $s), ([System.Drawing.Color]::FromArgb(30, 32, 44)), ([System.Drawing.Color]::FromArgb(12, 13, 18))
    $g.FillPath($grad, $bg)
    $o = $s * 0.2; $d = $s - 2 * $o
    $orb = New-Object System.Drawing.Drawing2D.LinearGradientBrush (New-Object System.Drawing.PointF $o, $o), (New-Object System.Drawing.PointF ($o + $d), ($o + $d)), ([System.Drawing.Color]::FromArgb(102, 191, 255)), ([System.Drawing.Color]::FromArgb(166, 140, 255))
    $g.FillEllipse($orb, $o, $o, $d, $d)
    $hl = New-Object System.Drawing.Drawing2D.GraphicsPath
    $hd = $d * 0.42
    $hl.AddEllipse($o + $d * 0.16, $o + $d * 0.14, $hd, $hd)
    $pgb = New-Object System.Drawing.Drawing2D.PathGradientBrush $hl
    $pgb.CenterColor = [System.Drawing.Color]::FromArgb(150, 255, 255, 255)
    $pgb.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 255, 255, 255))
    $g.FillPath($pgb, $hl)
    $g.Dispose()
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return , $ms.ToArray()
}
# PNG-compressed .ico (supported since Windows Vista).
$sizes = 16, 24, 32, 48, 64, 256
$pngs = @($sizes | ForEach-Object { , (New-IconPng $_) })
$ico = New-Object System.IO.MemoryStream
$w = New-Object System.IO.BinaryWriter $ico
$w.Write([UInt16]0); $w.Write([UInt16]1); $w.Write([UInt16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $dim = if ($sizes[$i] -ge 256) { 0 } else { $sizes[$i] }
    $w.Write([byte]$dim); $w.Write([byte]$dim); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([UInt16]1); $w.Write([UInt16]32)
    $w.Write([UInt32]$pngs[$i].Length); $w.Write([UInt32]$offset)
    $offset += $pngs[$i].Length
}
foreach ($png in $pngs) { $w.Write($png) }
$w.Flush()
[System.IO.File]::WriteAllBytes("$dist\Wisp.ico", $ico.ToArray())

# ---- Signing (optional) ----
function Find-Tool([string]$name, [string[]]$roots) {
    $roots | Where-Object { $_ -and (Test-Path $_) } |
        ForEach-Object { Get-ChildItem $_ -Recurse -Filter $name -ErrorAction SilentlyContinue } |
        Sort-Object @{ e = { $_.FullName -match '\x64\' } }, @{ e = { $_.VersionInfo.FileVersion } } -Descending |
        Select-Object -First 1 -ExpandProperty FullName
}
$toolRoots = "$env:ProgramFiles\Microsoft\ArtifactSigningClientTools", "${env:ProgramFiles(x86)}\Microsoft\ArtifactSigningClientTools",
    "$env:ProgramFiles\Microsoft\TrustedSigningClientTools", "${env:ProgramFiles(x86)}\Microsoft\TrustedSigningClientTools",
    "$env:LOCALAPPDATA\Microsoft\MicrosoftArtifactSigningClientTools", "$env:LOCALAPPDATA\Microsoft\MicrosoftTrustedSigningClientTools",
    "${env:ProgramFiles(x86)}\Windows Kits\10\bin", "$env:ProgramFiles\Windows Kits\10\bin"
$metadata = "$here\signing.json"
$signArgs = $null
if (Test-Path $metadata) {
    $dlib = Find-Tool "Azure.CodeSigning.Dlib.dll" $toolRoots
    if (-not $dlib) { throw "Azure signing plug-in not found. Run: winget install Microsoft.Azure.ArtifactSigningClientTools" }
    $signArgs = @("/tr", "http://timestamp.acs.microsoft.com", "/td", "SHA256", "/dlib", $dlib, "/dmdf", $metadata)
} elseif ($Pfx) {
    $signArgs = @("/tr", "http://timestamp.digicert.com", "/td", "SHA256", "/f", (Resolve-Path $Pfx).Path)
    if ($PfxPassword) { $signArgs += @("/p", $PfxPassword) }
} elseif ($Thumbprint) {
    $signArgs = @("/tr", "http://timestamp.digicert.com", "/td", "SHA256", "/sha1", $Thumbprint)
}
function Sign-File([string]$file) {
    if (-not $signArgs) { Write-Warning "Not signed: $file (add signing.json or pass -Pfx / -Thumbprint). Smart App Control may block it."; return }
    $signtool = Find-Tool "signtool.exe" $toolRoots
    if (-not $signtool) { throw "signtool.exe not found. Run: winget install Microsoft.Azure.ArtifactSigningClientTools" }
    & $signtool sign /v /fd SHA256 @signArgs $file
    if ($LASTEXITCODE -ne 0) { throw "Signing failed (signtool exit code $LASTEXITCODE)" }
    & $signtool verify /pa $file | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Signed, but Windows doesn't trust the signature" }
    Write-Host "Signed $file"
}

# ---- wisp.exe ----
Push-Location $here
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "Build failed: wisp.exe (cargo)" }
} finally { Pop-Location }
Copy-Item "$here\target\release\wisp.exe" "$dist\wisp.exe" -Force
Write-Host "Built $dist\wisp.exe"
Sign-File "$dist\wisp.exe"

# ---- WispHub.exe ----
& "$fw\csc.exe" /nologo /target:winexe /optimize+ `
    /out:"$dist\WispHub.exe" `
    /win32icon:"$dist\Wisp.ico" `
    /r:"$wpf\PresentationFramework.dll" /r:"$wpf\PresentationCore.dll" /r:"$wpf\WindowsBase.dll" `
    /r:"$fw\System.Xaml.dll" /r:System.dll /r:System.Core.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll `
    /r:"$fw\System.IO.Compression.dll" /r:"$fw\System.Web.Extensions.dll" `
    "$here\hub\*.cs"
if ($LASTEXITCODE -ne 0) { throw "Build failed: WispHub.exe" }
Write-Host "Built $dist\WispHub.exe"
Sign-File "$dist\WispHub.exe"

# ---- WispSetup.exe (carries everything inside) ----
& "$fw\csc.exe" /nologo /target:winexe /optimize+ `
    /out:"$dist\WispSetup.exe" `
    /win32icon:"$dist\Wisp.ico" `
    /resource:"$dist\wisp.exe",wisp.exe `
    /resource:"$dist\WispHub.exe",WispHub.exe `
    /r:System.dll /r:System.Core.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll `
    "$here\installer\Setup.cs"
if ($LASTEXITCODE -ne 0) { throw "Build failed: WispSetup.exe" }
Write-Host "Built $dist\WispSetup.exe"
Sign-File "$dist\WispSetup.exe"
