[CmdletBinding()]
param([switch]$Offline)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    $tools = Join-Path $PWD 'target\installer-tools'
    $archive = Join-Path $tools 'inno.zip'
    $compiler = Join-Path $tools 'inno\tools\ISCC.exe'
    $hash = 'F780898E402FF80612CC8D9FCB8C6E02932BD1CB4C900FFDAA31F9341CFB49F4'
    if (!(Test-Path -LiteralPath $archive)) {
        if ($Offline) { throw 'Run the installer build online once to cache Inno Setup 6.7.3.' }
        New-Item -ItemType Directory $tools -Force | Out-Null
        Invoke-WebRequest 'https://api.nuget.org/v3-flatcontainer/tools.innosetup/6.7.3/tools.innosetup.6.7.3.nupkg' -OutFile $archive -UseBasicParsing
    }
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $hash) { throw 'Inno Setup package checksum mismatch.' }
    if (!(Test-Path -LiteralPath $compiler)) {
        Expand-Archive -LiteralPath $archive -DestinationPath "$tools\inno" -Force
    }
    $argsBuild = @('build','--config','installer/static.toml','--target','x86_64-pc-windows-msvc','--release','--locked')
    if ($Offline) { $argsBuild += '--offline' }
    & cargo @argsBuild
    if ($LASTEXITCODE) { throw 'Application build failed.' }
    $app = Get-Item 'target\x86_64-pc-windows-msvc\release\UCE-Atlas.exe'
    $version = $app.VersionInfo.ProductVersion
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a numeric release version (major.minor.patch).' }
    & $compiler /Q installer/uce.iss
    if ($LASTEXITCODE) { throw "ISCC failed with code $LASTEXITCODE." }
    $package = Get-Item "dist\UCE-Atlas-$version-Windows-x64-Setup.exe"
    if ($package.VersionInfo.ProductVersion.Trim() -ne $version) { throw 'Installer version mismatch.' }
    $checksum = (Get-FileHash $package.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$checksum  $($package.Name)" | Set-Content "$($package.FullName).sha256" -Encoding ascii
    Write-Output $package.FullName
} finally {
    Pop-Location
}
