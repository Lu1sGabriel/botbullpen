<#
.SYNOPSIS
Fails when a program asks for a library that a clean Windows does not have.

.DESCRIPTION
Reads the two tables of the .exe that name libraries: the ones that Windows loads with the program, and the ones that it
loads at the first use. A library that the program looks for by itself is in neither of them.
The format: https://learn.microsoft.com/windows/win32/debug/pe-format

.EXAMPLE
installer\check-imports.ps1 target\release\botbullpen-desktop.exe
#>
param([Parameter(Mandatory)] [string] $Program)
$ErrorActionPreference = 'Stop'

<# Every Windows 10 and 11 has these. A new name here needs a source that says so: being in the computer of whoever
compiles proves nothing. #>
$ofWindows = @(
    'advapi32.dll'
    'api-ms-win-core-synch-l1-2-0.dll'
    'bcryptprimitives.dll'
    'combase.dll'
    'dwmapi.dll'
    'dxgi.dll'
    'gdi32.dll'
    'imm32.dll'
    'kernel32.dll'
    'ntdll.dll'
    'ole32.dll'
    'oleaut32.dll'
    'setupapi.dll'
    'shell32.dll'
    'uiautomationcore.dll'
    'user32.dll'
    'userenv.dll'
    'uxtheme.dll'
    'ws2_32.dll'
)

$path = (Resolve-Path -LiteralPath $Program).ProviderPath
$bytes = [IO.File]::ReadAllBytes($path)

function Read-Short([int] $At) {
    [BitConverter]::ToUInt16($bytes, $At)
}

function Read-Number([int] $At) {
    [BitConverter]::ToUInt32($bytes, $At)
}

$head = Read-Number 0x3c
$optionalHead = $head + 24
$is64Bits = (Read-Number $head) -eq 0x4550 -and (Read-Short $optionalHead) -eq 0x20b
if (-not $is64Bits) {
    throw "Não é um programa de 64 bits para Windows: $path"
}
$firstSection = $optionalHead + (Read-Short ($head + 20))
$sections = foreach ($index in 0..((Read-Short ($head + 6)) - 1)) {
    $section = $firstSection + 40 * $index
    [pscustomobject]@{
        Address = Read-Number ($section + 12)
        Size = Read-Number ($section + 16)
        Place = Read-Number ($section + 20)
    }
}

<# The place in the file of an address of the loaded program. #>
function Find-Place([uint32] $Address) {
    foreach ($section in $sections) {
        if ($Address -ge $section.Address -and $Address -lt $section.Address + $section.Size) {
            return $Address - $section.Address + $section.Place
        }
    }
    throw "Não entendi a lista de bibliotecas de $path"
}

<# The names in one of the tables, whose last entry has no name. #>
function Read-Library([int] $Table, [int] $EntryBytes, [int] $NameAt) {
    $address = Read-Number ($optionalHead + 112 + 8 * $Table)
    if ($address -eq 0) {
        return
    }
    $entry = Find-Place $address
    while ($name = Read-Number ($entry + $NameAt)) {
        $start = Find-Place $name
        $end = [Array]::IndexOf($bytes, [byte] 0, $start)
        [Text.Encoding]::ASCII.GetString($bytes, $start, $end - $start)
        $entry += $EntryBytes
    }
}

$loadedAtTheStart = @(Read-Library -Table 1 -EntryBytes 20 -NameAt 12)
$loadedLater = @(Read-Library -Table 13 -EntryBytes 32 -NameAt 4)
if (-not $loadedAtTheStart) {
    throw "Não achei a lista de bibliotecas de $path"
}
# Windows 10 brings the Universal C Runtime: https://learn.microsoft.com/cpp/windows/universal-crt-deployment
$unknown = $loadedAtTheStart + $loadedLater |
    Where-Object { $_ -notin $ofWindows -and $_ -notlike 'api-ms-win-crt-*' } |
    Sort-Object -Unique
if ($unknown) {
    throw "Um Windows limpo pode não ter o que o programa pede, e ele não abriria: $($unknown -join ', '). " +
        "Se for VCRUNTIME ou MSVCP, o .cargo\config.toml não valeu. Programa: $path"
}
