<#
.SYNOPSIS
Fails when a program still has the folder of whoever compiled it, which has the name of that person.

.DESCRIPTION
The compiler writes the path of each source file in the messages of a failure. `trim-paths`, in Cargo.toml, takes the
personal part out of them. This looks in the ready program, because a tool or a library may write a path by another way.
It finds the text in UTF-8 and in UTF-16, with any separator, and ignores the case, as Windows does. The exception is a letter
with an accent in UTF-8: it is only found in the case that it has in the name of the folder.

.EXAMPLE
installer\check-personal-paths.ps1 target\release\botbullpen-desktop.exe
#>
param([Parameter(Mandatory)] [string] $Program)
$ErrorActionPreference = 'Stop'

<# Each byte becomes one character, so the search of texts, which is quick, also serves for bytes. #>
$oneByteEach = [Text.Encoding]::GetEncoding(28591)

$path = (Resolve-Path -LiteralPath $Program).ProviderPath
$content = $oneByteEach.GetString([IO.File]::ReadAllBytes($path))

function Measure-Text([string] $Text) {
    $count = 0
    $at = -1
    while (($at = $content.IndexOf($Text, $at + 1, [StringComparison]::OrdinalIgnoreCase)) -ge 0) {
        $count++
    }
    $count
}

$folder = $env:USERPROFILE.TrimEnd('\')
$count = 0
# The last one is how a text with escapes, as the ones of `{:?}` and of JSON, writes the separator.
foreach ($separator in '\', '/', '\\') {
    $text = $folder.Replace('\', $separator)
    foreach ($encoding in [Text.Encoding]::UTF8, [Text.Encoding]::Unicode) {
        $count += Measure-Text $oneByteEach.GetString($encoding.GetBytes($text))
    }
}
if ($count) {
    throw "O programa tem $count vezes a pasta de quem o compilou ($folder), e ela iria para todo mundo. " +
        "Compile com --release: é nesse perfil que o trim-paths do Cargo.toml a tira. Programa: $path"
}
