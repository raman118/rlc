$ErrorActionPreference = 'Stop'
$script = Join-Path $PSScriptRoot '../../install.ps1'
$tokens = $null
$errors = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($script, [ref]$tokens, [ref]$errors)
if ($errors.Count) { throw ($errors | Out-String) }
$temporary = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory $temporary | Out-Null
try {
    $archive = Join-Path $temporary 'fixture.exe'
    Set-Content $archive 'not an executable'
    $sums = Join-Path $temporary 'SHA256SUMS'
    Set-Content $sums ((('0' * 64) + '  fixture.exe'))
    $prefix = Join-Path $temporary 'installed'
    $failed = $false
    try { & $script -Archive $archive -Checksums $sums -Prefix $prefix } catch { $failed = $true }
    if (!$failed -or (Test-Path $prefix)) { throw 'Checksum mismatch did not fail before installation' }
    $failed = $false
    try { & $script -Version '0.1.0' -ReleaseBaseUrl 'http://example.com' -Prefix $prefix } catch { $failed = $true }
    if (!$failed -or (Test-Path $prefix)) { throw 'Insecure external transport accepted' }
} finally { Remove-Item -Recurse -Force $temporary }
