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
    $api = 'http://127.0.0.1:19340'
    $profileRoot = Join-Path $env:APPDATA 'com.dockpanda.desktop'
    $tokenFile = Join-Path $profileRoot 'api-token'
    $ready = $false
    for ($attempt = 0; $attempt -lt 15; $attempt++) {
        try {
            $health = Invoke-WebRequest "$api/health" -TimeoutSec 2
            if (($health.StatusCode -eq 204) -and (Test-Path $tokenFile)) {
                $ready = $true
                break
            }
        }
        catch {
            Start-Sleep -Seconds 1
        }
    }
    if (!$ready) { throw 'The installed launcher did not start its local API' }

    $headers = @{ Authorization = "Bearer $((Get-Content $tokenFile -Raw).Trim())" }
    $profiles = @()
    $panels = @()
    foreach ($name in 'smoke-personal', 'smoke-work') {
        $created = Invoke-RestMethod "$api/v1/profiles" -Method Post -Headers $headers `
            -ContentType 'application/json' -Body (@{ name = $name } | ConvertTo-Json -Compress) -TimeoutSec 15
        if ($created.name -ne $name -or !$created.id) { throw "Profile creation failed for $name" }
        $profiles += $created.id

        $window = Invoke-RestMethod "$api/v1/windows" -Method Post -Headers $headers `
            -ContentType 'application/json' -Body (@{ url = "$api/health"; profile = $name } | ConvertTo-Json -Compress) -TimeoutSec 15
        if ($window.profile -ne $name -or !$window.windowId) { throw "Window opening failed for $name" }
        $panels += $window.windowId
    }
    if ($profiles[0] -eq $profiles[1] -or $panels[0] -eq $panels[1]) {
        throw 'The two profile requests returned duplicate identifiers'
    }
    Write-Host "Installed and started DockPanda $Version and opened two profile windows"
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
