<#
.SYNOPSIS
Makes the installer: target\installer\BotBullpen-Setup-<version>.exe.

.DESCRIPTION
Compiles the program, checks that a clean Windows has what it asks for and that no folder of whoever compiles is in it,
draws the pictures of the installer, collects the notices of the licenses and compiles botbullpen.iss. It needs Inno
Setup 6.7 or newer, which it does not install.
#>
$ErrorActionPreference = 'Stop'

<# The folders where Inno Setup installs itself, for all the users or for one, and the one that it wrote in the registry. #>
function Find-InnoSetupCompiler {
    $entry = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Inno Setup 6_is1'
    $registered = "HKCU:\$entry", "HKLM:\$entry", "HKLM:\$($entry -replace '^Software', 'Software\WOW6432Node')" |
        ForEach-Object { (Get-ItemProperty -LiteralPath $_ -ErrorAction Ignore).InstallLocation }
    $usual = "$env:LOCALAPPDATA\Programs", ${env:ProgramFiles(x86)}, $env:ProgramFiles |
        Where-Object { $_ } |
        ForEach-Object { Join-Path $_ 'Inno Setup 6' }
    @($registered) + $usual |
        Where-Object { $_ } |
        ForEach-Object { Join-Path $_ 'ISCC.exe' } |
        Where-Object { Test-Path -LiteralPath $_ } |
        Select-Object -First 1
}

<# Runs a program and stops everything when it fails. #>
function Invoke-Step([string] $Failure, [string] $Program, [string[]] $Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw $Failure
    }
}

<# What cargo tells about the project. It writes in UTF-8, and PowerShell reads in the encoding of the console, which would
spoil the accents of a folder. #>
function Read-ProjectMetadata {
    $consoleEncoding = [Console]::OutputEncoding
    [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
    try {
        Invoke-Step 'O cargo não leu o projeto.' cargo @('metadata', '--format-version', '1', '--no-deps', '--locked') |
            ConvertFrom-Json
    }
    finally {
        [Console]::OutputEncoding = $consoleEncoding
    }
}

$compiler = Find-InnoSetupCompiler
if (-not $compiler) {
    Write-Host 'Não achei o Inno Setup 6. Baixe a versão 6.7 ou mais nova em https://jrsoftware.org/isdl.php, instale e rode este script de novo.'
    exit 1
}

# With one of them, cargo ignores .cargo\config.toml, and the program would not open in a clean Windows.
$flags = 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS' | Where-Object { Test-Path "Env:$_" }
if ($flags) {
    Write-Host "A variável $($flags -join ' e ') muda como o programa é compilado, e o instalador sairia errado. Tire-a deste terminal e rode de novo:"
    $flags | ForEach-Object { Write-Host "Remove-Item Env:$_" }
    exit 1
}

Push-Location (Split-Path $PSScriptRoot)
try {
    $metadata = Read-ProjectMetadata
    $version = ($metadata.packages | Where-Object name -eq 'botbullpen-desktop').version
    $target = $metadata.target_directory
    $package = Join-Path $target 'package-files'
    $output = Join-Path $target 'installer'
    $program = Join-Path $target 'release\botbullpen-desktop.exe'

    Invoke-Step 'O programa não compilou.' cargo @('build', '--release', '--locked', '-p', 'botbullpen-desktop')
    & "$PSScriptRoot\check-imports.ps1" $program
    & "$PSScriptRoot\check-personal-paths.ps1" $program
    Invoke-Step 'As imagens e os avisos de licença não ficaram prontos.' cargo @(
        'run', '--locked', '-p', 'botbullpen-desktop', '--example', 'package_files', '--', $package
    )
    Invoke-Step 'O instalador não compilou.' $compiler @(
        '/Qp'
        "/O$output"
        "/DVersion=$version"
        "/DProgramFile=$program"
        "/DPackageFolder=$package"
        'installer\botbullpen.iss'
    )
    Write-Host "Pronto: $(Join-Path $output "BotBullpen-Setup-$version.exe")"
}
finally {
    Pop-Location
}
