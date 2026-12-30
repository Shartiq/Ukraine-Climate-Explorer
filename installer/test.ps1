# Run after build.ps1. The test installer has a separate AppId and shortcut names.
[CmdletBinding()]
param([string]$PreviousExe)
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    $work=Join-Path $PWD 'target\installer-test'
    $compiler=Join-Path $PWD 'target\installer-tools\inno\tools\ISCC.exe'
    $app=Get-Item 'target\x86_64-pc-windows-msvc\release\UCE-Atlas.exe'
    $version=$app.VersionInfo.ProductVersion
    $key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Shartiq.UCE.Atlas.Smoke_is1'
    $linkName='UCE Atlas Installer Test.lnk'
    $desktop=Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) $linkName
    $menu=Join-Path ([Environment]::GetFolderPath('Programs')) $linkName
    $dest=Join-Path $work 'installed'
    $exe=Join-Path $dest 'UCE-Atlas.exe'
    $uninstall=Join-Path $dest 'Uninstall\unins000.exe'
    foreach($path in @($key,$desktop,$menu,$dest)) {
        if(Test-Path -LiteralPath $path){throw "Test path already exists: $path"}
    }
    New-Item -ItemType Directory $work -Force|Out-Null
    $previousVersion='0.1.0'
    if ($PreviousExe) {
        $previous=Get-Item -LiteralPath $PreviousExe
        if ($previous.VersionInfo.ProductVersion -ne $previousVersion -or $previous.VersionInfo.OriginalFilename -ne 'UCE-Atlas.exe') {throw 'Expected the previous Atlas 0.1.0 executable'}
        Copy-Item -LiteralPath $previous.FullName -Destination (Join-Path $work 'previous.exe') -Force
    } else {
        # CI can exercise the same version transition without downloading a release.
        $kits=Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\bin'
        $rc=Get-ChildItem "$kits\*\x64\rc.exe"|Sort-Object FullName|Select-Object -Last 1
        & $rc.FullName /nologo '/dUCE_VERSION=0,1,0,0' '/dUCE_STRING_VERSION="0.1.0"' /fo target/installer-test/old.res assets/uce.rc
        if($LASTEXITCODE){throw 'RC failed'}
        'fn main() {}'|Set-Content target/installer-test/old.rs -Encoding ascii
        rustc target/installer-test/old.rs -C link-arg=target/installer-test/old.res -o target/installer-test/previous.exe
        if($LASTEXITCODE){throw 'Fixture build failed'}
    }
    & $compiler /Q /DSmoke /DPrevious installer/uce.iss
    if($LASTEXITCODE){throw 'Old setup build failed'}
    & $compiler /Q /DSmoke installer/uce.iss
    if($LASTEXITCODE){throw 'Setup build failed'}
    $old=Join-Path $work "smoke-$previousVersion.exe"
    $new=Join-Path $work "smoke-$version.exe"
    function Invoke-UceSmokeProcess([string]$file,[string]$step,[string]$options,[int]$expected=0) {
        $arguments="/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG=""$work\$step.log"" $options"
        $process=Start-Process -FilePath $file -ArgumentList $arguments -WindowStyle Hidden -Wait -PassThru
        if($process.ExitCode -ne $expected){throw "$step returned $($process.ExitCode). See $work\$step.log"}
        Write-Host "$step passed"
    }
    function Assert-UceTestInstall([string]$expectedVersion) {
        if((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne $expectedVersion){throw 'Wrong executable version'}
        $entry=Get-ItemProperty -LiteralPath $key
        if($entry.DisplayVersion -ne $expectedVersion -or $entry.DisplayName -ne 'UCE Atlas Installer Test'){throw 'Wrong uninstall registration'}
        $shell=New-Object -ComObject WScript.Shell
        foreach($shortcut in @($menu,$desktop)){
            if($shell.CreateShortcut($shortcut).TargetPath -ne $exe){throw "Incorrect shortcut: $shortcut"}
        }
    }
    try {
        Invoke-UceSmokeProcess $old 'install' "/LANG=uk /TASKS=desktopicon /DIR=""$dest"""
        Assert-UceTestInstall $previousVersion
        if ($PreviousExe -and (Get-FileHash $exe).Hash -ne (Get-FileHash $previous.FullName).Hash) {throw 'Previous binary mismatch'}
        $marker=Join-Path $dest 'keep-test.txt'
        'keep'|Set-Content -LiteralPath $marker
        Invoke-UceSmokeProcess $new 'upgrade' '/LANG=en'
        Assert-UceTestInstall $version
        if((Get-FileHash $exe).Hash -ne (Get-FileHash $app.FullName).Hash){throw 'Installed file differs from release'}
        Invoke-UceSmokeProcess $new 'repair' ''
        Assert-UceTestInstall $version
        Invoke-UceSmokeProcess $old 'downgrade-block' '' 7
        Assert-UceTestInstall $version
    } finally {
        if(Test-Path -LiteralPath $uninstall){Invoke-UceSmokeProcess $uninstall 'uninstall' ''}
    }
    foreach($path in @($key,$desktop,$menu,$exe,$uninstall)){
        if(Test-Path -LiteralPath $path){throw "Left over: $path"}
    }
    if((Get-Content -LiteralPath $marker) -ne 'keep'){throw 'Unowned file lost'}
    Remove-Item -LiteralPath $marker
    [System.IO.Directory]::Delete($dest,$false)
    Write-Host 'Verified uninstall registration, shortcuts, app hash and preservation of unrelated files.'
} finally {
    Pop-Location
}
