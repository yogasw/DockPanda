param(
    [Parameter(Mandatory = $true)][string]$Msi,
    [Parameter(Mandatory = $true)][string]$Version,
    # When set, measure startup time and memory right after the first install
    # and write the JSON report here. The result never fails this script.
    [string]$PerfOutput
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

    if ($PerfOutput) {
        # Runs before the smoke launch so the first launch is the first one
        # after install. Targets are reported, not enforced.
        try {
            $measure = Join-Path $PSScriptRoot 'measure-startup.py'
            & python $measure --exe $path.FullName --os windows --out $PerfOutput --runs 10 --version $Version
            if ($LASTEXITCODE -ne 0) { Write-Warning "Startup measurement exited with code $LASTEXITCODE" }
        }
        catch { Write-Warning "Startup measurement failed: $_" }
    }

    # DockPanda has no server to ask. It counts as started when its main window exists and
    # the process is still running a few seconds later.
    function Wait-LauncherReady($launcher) {
        for ($attempt = 0; $attempt -lt 25; $attempt++) {
            $launcher.Refresh()
            if ($launcher.HasExited) {
                throw "DockPanda exited during startup with code $($launcher.ExitCode)"
            }
            if ($launcher.MainWindowHandle -ne 0) {
                Start-Sleep -Seconds 5
                $launcher.Refresh()
                if ($launcher.HasExited) {
                    throw "DockPanda exited right after its window appeared, with code $($launcher.ExitCode)"
                }
                return
            }
            Start-Sleep -Seconds 1
        }
        throw 'The installed launcher failed to create a window'
    }
    $process = Start-Process $path.FullName -PassThru
    Wait-LauncherReady $process
    if (!$process.CloseMainWindow() -or !$process.WaitForExit(20000)) {
        throw 'The installed launcher did not shut down cleanly'
    }
    $process = Start-Process $path.FullName -PassThru
    Wait-LauncherReady $process
    Write-Host "Installed DockPanda $Version, started it, closed it cleanly and started it again"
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
