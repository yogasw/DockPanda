param(
    [Parameter(Mandatory = $true)][string]$Msi,
    [Parameter(Mandatory = $true)][string]$Version
)

$ErrorActionPreference = 'Stop'
$installer = (Resolve-Path $Msi).Path
$prefix = Join-Path $env:RUNNER_TEMP "dockpanda-smoke-$([guid]::NewGuid())"
$installLog = Join-Path $env:RUNNER_TEMP 'dockpanda-msi-install.log'
$process = $null
$fixture = $null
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

    $api = 'http://127.0.0.1:19340'
    $profileRoot = Join-Path $env:APPDATA 'com.dockpanda.desktop'
    $tokenFile = Join-Path $profileRoot 'api-token'
    function Wait-LauncherReady($launcher) {
        for ($attempt = 0; $attempt -lt 25; $attempt++) {
            $launcher.Refresh()
            if ($launcher.HasExited) {
                throw "DockPanda exited during startup with code $($launcher.ExitCode)"
            }
            if ($launcher.MainWindowHandle -ne 0 -and (Test-Path $tokenFile)) {
                try {
                    $health = Invoke-WebRequest "$api/health" -TimeoutSec 2
                    if ($health.StatusCode -eq 204) { return }
                }
                catch {
                    # The desktop host starts its local API on a background task.
                }
            }
            Start-Sleep -Seconds 1
        }
        throw 'The installed launcher failed to create a window and respond on its local API'
    }
    $process = Start-Process $path.FullName -PassThru
    Wait-LauncherReady $process

    $headers = @{ Authorization = "Bearer $((Get-Content $tokenFile -Raw).Trim())" }
    $fixtureUrl = 'http://127.0.0.1:19341'
    $results = Join-Path $env:RUNNER_TEMP "dockpanda-profiles-$([guid]::NewGuid())"
    $fixtureScript = Join-Path $PSScriptRoot 'profile-smoke-fixture.py'
    $fixture = Start-Process python -ArgumentList "`"$fixtureScript`" `"$results`"" -PassThru
    Start-Sleep -Seconds 2
    Invoke-WebRequest "$fixtureUrl/health" -TimeoutSec 5 | Out-Null

    function Open-TestPage($name, $phase, $expected) {
        if (!$expected) { $expected = $name }
        $url = "$fixtureUrl/$phase/$name"
        $profileName = "smoke-$name"
        $window = Invoke-RestMethod "$api/v1/windows" -Method Post -Headers $headers `
            -ContentType 'application/json' -Body (@{ url = $url; profile = $profileName } | ConvertTo-Json -Compress) -TimeoutSec 15
        if ($window.profile -ne $profileName -or !$window.windowId) { throw "Opening $phase failed for $profileName" }

        $proof = Join-Path $results "$phase-$name.txt"
        for ($attempt = 0; $attempt -lt 20 -and !(Test-Path $proof); $attempt++) {
            Start-Sleep -Milliseconds 500
        }
        if (!(Test-Path $proof)) { throw "The WebView never reached $url" }
        if ($phase -ne 'seed' -and (Get-Content $proof -Raw) -ne $expected) {
            throw "Profile $profileName did not return the expected result during $phase"
        }
        return $window.windowId
    }

    $profiles = @()
    $panels = @()
    foreach ($name in 'personal', 'work') {
        $profileName = "smoke-$name"
        $created = Invoke-RestMethod "$api/v1/profiles" -Method Post -Headers $headers `
            -ContentType 'application/json' -Body (@{ name = $profileName } | ConvertTo-Json -Compress) -TimeoutSec 15
        if ($created.name -ne $profileName -or !$created.id) { throw "Profile creation failed for $profileName" }
        $profiles += $created.id
        $panels += Open-TestPage $name 'seed'
    }
    if ($profiles[0] -eq $profiles[1] -or $panels[0] -eq $panels[1]) {
        throw 'The two profile requests returned duplicate identifiers'
    }
    foreach ($name in 'personal', 'work') { Open-TestPage $name 'verify' | Out-Null }

    if (!$process.CloseMainWindow() -or !$process.WaitForExit(20000)) {
        throw 'The installed launcher did not shut down cleanly'
    }
    $process = Start-Process $path.FullName -PassThru
    Wait-LauncherReady $process
    foreach ($name in 'personal', 'work') { Open-TestPage $name 'restart' | Out-Null }
    Write-Host "Installed DockPanda $Version and verified two isolated profile cookies across restart"

    $extensionRoot = Join-Path $profileRoot "profile-extensions\$($profiles[1])"
    New-Item -Force -ItemType Directory -Path $extensionRoot | Out-Null
    $extensionSource = Join-Path (Split-Path $PSScriptRoot -Parent) 'examples\mv3-local-witness'
    Copy-Item $extensionSource -Destination $extensionRoot -Recurse
    Open-TestPage 'work' 'seed' | Out-Null
    Start-Sleep -Seconds 2
    Open-TestPage 'work' 'extension' 'present' | Out-Null
    Open-TestPage 'personal' 'extension' 'absent' | Out-Null
    Write-Host 'Verified unpacked Manifest V3 content script only loaded in the opted-in profile'
}
finally {
    if ($fixture -and !$fixture.HasExited) { Stop-Process -Id $fixture.Id -Force }
    if ($process -and !$process.HasExited) {
        Stop-Process -Id $process.Id -Force
        $process.WaitForExit()
    }
    if ($installed) {
        $result = Start-Process msiexec.exe -ArgumentList "/x `"$installer`" /qn /norestart" -Wait -PassThru
        if ($result.ExitCode -notin 0, 3010) { throw "MSI uninstall failed with code $($result.ExitCode)" }
    }
}
