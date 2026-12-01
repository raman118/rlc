$ErrorActionPreference = 'Stop'
$version = (python packaging/distribute.py version).Trim()
$base = (Resolve-Path target/distribution).Path
$assets = Join-Path $base 'artifacts'
foreach ($kind in @('exe', 'msi')) {
    $install = Join-Path $base "install-test-$kind"
    if ($kind -eq 'exe') {
        $file = Join-Path $assets "rlc-$version-windows-x86_64-setup.exe"
        $p = Start-Process -FilePath $file -ArgumentList @('/S', "/D=$install") -Wait -PassThru
    } else {
        $file = Join-Path $assets "rlc-$version-windows-x86_64.msi"
        $p = Start-Process msiexec.exe -ArgumentList @('/i', "`"$file`"", '/qn', "INSTALLFOLDER=`"$install`"", '/L*v', "`"$base/msi-install.log`"") -Wait -PassThru
    }
    if ($p.ExitCode -ne 0) { throw "$kind installation failed: $($p.ExitCode)" }
    python packaging/smoke_native.py "$install/rlc.exe" target/distribution/sample.mkv --output "target/distribution/smoke-$kind"
    if ($LASTEXITCODE -ne 0) { throw "$kind probe failed" }
    if (!(Test-Path 'HKCU:\Software\Classes\RLC.Media\shell\open\command')) { throw 'Missing Open With registration' }
    Set-Content "$install/user-file.keep" 'Uninstaller must preserve unowned files'
    if ($kind -eq 'exe') {
        # _?= runs NSIS uninstallation in place and makes the parent wait.
        $p = Start-Process "$install/Uninstall.exe" -ArgumentList @('/S', "_?=$install") -Wait -PassThru
    } else {
        $p = Start-Process msiexec.exe -ArgumentList @('/x', "`"$file`"", '/qn', '/L*v', "`"$base/msi-uninstall.log`"") -Wait -PassThru
    }
    if ($p.ExitCode -ne 0) { throw "$kind uninstallation failed: $($p.ExitCode)" }
    if (Test-Path "$install/rlc.exe") { throw 'Installed binary remains' }
    if (!(Test-Path "$install/user-file.keep")) { throw 'Uninstaller removed user data' }
    if (Test-Path 'HKCU:\Software\Classes\RLC.Media\shell\open\command') { throw 'File association remains' }
}
