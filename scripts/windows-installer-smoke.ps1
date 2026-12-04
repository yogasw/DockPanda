param(
    [Parameter(Mandatory = $true)][string]$Msi,
    [Parameter(Mandatory = $true)][string]$Version
)

$ErrorActionPreference = 'Stop'
$installer = (Resolve-Path $Msi).Path
$prefix = Join-Path $env:RUNNER_TEMP "dockpanda-smoke-$([guid]::NewGuid())"
$installLog = Join-Path $env:RUNNER_TEMP 'dockpanda-msi-install.log'
$process = $null
$installed = $false

try {
    $arguments = "/i `"$installer`" /qn /norestart INSTALLDIR=`"$prefix`" /L*v `"$installLog`""
    $result = Start-Process msiexec.exe -ArgumentList $arguments -Wait -PassThru
    if ($result.ExitCode -notin 0, 3010) {
        Get-Content $installLog -Tail 70
        throw "MSI installation failed with code $($result.ExitCode)"
    }
    $installed = $true

    $name = 'dockpanda.exe'
    $path = Get-ChildItem -Path @($prefix, "${env:ProgramFiles}\DockPanda", "${env:ProgramFiles(x86)}\DockPanda") `
        -Filter $name -File -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if (!$path) { throw "Installed $name is missing" }

    $versionFile = Join-Path $env:RUNNER_TEMP 'dockpanda-version.txt'
    $versionCheck = Start-Process $path.FullName -ArgumentList '--version' -Wait -PassThru `
        -RedirectStandardOutput $versionFile
    if ($versionCheck.ExitCode -ne 0) { throw "Version check exited with code $($versionCheck.ExitCode)" }
    if ((Get-Content $versionFile -Raw) -notmatch "(?<![\d.])$([regex]::Escape($Version))(?![\d.])") {
        throw "Expected executable version $Version"
    }

    $process = Start-Process $path.FullName -PassThru
    Start-Sleep -Seconds 8
    $process.Refresh()
    if ($process.HasExited) { throw "DockPanda exited during startup with code $($process.ExitCode)" }
    if ($process.MainWindowHandle -eq 0) { throw 'DockPanda did not create its main window' }
    Write-Host "Installed and started DockPanda $Version"
}
finally {
    if ($process -and !$process.HasExited) {
        Stop-Process -Id $process.Id -Force
        $process.WaitForExit()
    }
    if ($installed) {
        $result = Start-Process msiexec.exe -ArgumentList "/x `"$installer`" /qn /norestart" -Wait -PassThru
        if ($result.ExitCode -notin 0, 3010) { throw "MSI uninstall failed with code $($result.ExitCode)" }
    }
}
