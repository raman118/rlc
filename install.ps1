# Per-user installation through the release NSIS installer; never elevates.
[CmdletBinding()]
param(
    [string]$Version,
    [string]$Archive,
    [string]$Checksums,
    [string]$Prefix = (Join-Path $env:LOCALAPPDATA 'Programs\RLC'),
    [string]$ReleaseBaseUrl = 'https://github.com/raman118/rlc/releases/download',
    [switch]$Uninstall
)
$ErrorActionPreference = 'Stop'
if ($Uninstall) {
    $uninstaller = Join-Path $Prefix 'Uninstall.exe'
    if (!(Test-Path -LiteralPath $uninstaller -PathType Leaf)) { throw "RLC is not installed at $Prefix" }
    $process = Start-Process -FilePath $uninstaller -ArgumentList @('/S', "_?=$Prefix") -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "RLC uninstall failed: $($process.ExitCode)" }
    return
}
$temporary = $null
try {
    if ($Archive) {
        if (!$Checksums -or $Version) { throw '-Archive requires -Checksums and cannot be combined with -Version' }
        $Archive = (Resolve-Path -LiteralPath $Archive).Path
        $Checksums = (Resolve-Path -LiteralPath $Checksums).Path
    } else {
        if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Supply -Version or offline -Archive and -Checksums' }
        $uri = [uri]$ReleaseBaseUrl
        if (!$uri.IsAbsoluteUri -or $uri.UserInfo -or $uri.Query -or $uri.Fragment -or
            ($uri.Scheme -ne 'https' -and !($uri.Scheme -eq 'http' -and $uri.IsLoopback))) {
            throw 'Release downloads require HTTPS (HTTP allowed only for loopback CI)'
        }
        $temporary = Join-Path ([IO.Path]::GetTempPath()) ('rlc-' + [guid]::NewGuid().ToString())
        New-Item -ItemType Directory $temporary | Out-Null
        $name = "rlc-$Version-windows-x86_64-setup.exe"
        $Archive = Join-Path $temporary $name
        $Checksums = Join-Path $temporary 'SHA256SUMS'
        $base = $ReleaseBaseUrl.TrimEnd('/') + "/v$Version/"
        Invoke-WebRequest ($base + $name) -OutFile $Archive -TimeoutSec 60
        Invoke-WebRequest ($base + 'SHA256SUMS') -OutFile $Checksums -TimeoutSec 60
    }
    $name = [IO.Path]::GetFileName($Archive)
    $digests = @(Get-Content -LiteralPath $Checksums | ForEach-Object {
        if ($_ -match '^([a-fA-F0-9]{64})\s+\*?(.+)$' -and $Matches[2] -ceq $name) { $Matches[1] }
    })
    if ($digests.Count -ne 1 -or (Get-FileHash -Algorithm SHA256 -LiteralPath $Archive).Hash -ine $digests[0]) {
        throw 'Installer checksum missing, ambiguous or mismatched'
    }
    $process = Start-Process -FilePath $Archive -ArgumentList @('/S', "/D=$Prefix") -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "RLC installation failed: $($process.ExitCode)" }
    if (!(Test-Path -LiteralPath (Join-Path $Prefix 'rlc.exe'))) { throw 'Installed RLC binary missing' }
    Write-Output "Installed RLC per user at $Prefix. Start menu and Open With use the NSIS owned-file installer."
} finally {
    if ($temporary) { Remove-Item -LiteralPath $temporary -Recurse -Force }
}
