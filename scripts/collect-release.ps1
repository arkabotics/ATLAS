# Collect the runnable Windows build without installing anything.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'src-tauri\target' }
$build = Join-Path $target 'release'
$version = (Get-Content -LiteralPath (Join-Path $root 'package.json') -Raw | ConvertFrom-Json).version
$release = Join-Path $root 'release'
$portable = Join-Path $release "portable-$version"
$notices = Join-Path $portable 'licenses'
$base = "Arkabotics-AI-Studio-$version-x64"
$setup = Join-Path $release "$base.msi"
$zip = Join-Path $release "$base-portable.zip"
$installer = Join-Path $build "bundle\msi\Arkabotics AI Studio_${version}_x64_en-US.msi"
New-Item -ItemType Directory -Path $notices -Force | Out-Null
$files = @()
foreach ($name in 'arkabotics.exe','WebView2Loader.dll') {
    $source = Join-Path $build $name
    if ($name -eq 'WebView2Loader.dll' -and !(Test-Path -LiteralPath $source)) {continue}
    $files += Copy-Item -LiteralPath $source -Destination $portable -PassThru
}
foreach ($name in '@fontsource-variable\inter','@fontsource\jetbrains-mono','lucide-react','react','react-dom','monaco-editor') {
    $file = Join-Path $root "node_modules\$name\LICENSE"
    if (Test-Path -LiteralPath $file) {
        $files += Copy-Item -LiteralPath $file -Destination (Join-Path $notices "$(Split-Path $name -Leaf).txt") -PassThru
    }
}
Copy-Item -LiteralPath $installer -Destination $setup
# Only include the known application files. Never archive a user's portable directory verbatim.
Add-Type -AssemblyName System.IO.Compression.FileSystem
$stream = [System.IO.File]::Open($zip, [System.IO.FileMode]::Create)
try {
    $archive = [System.IO.Compression.ZipArchive]::new($stream, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($file in $files) {
            $relative = $file.FullName.Substring($portable.Length + 1).Replace('\','/')
            [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$file.FullName,$relative) | Out-Null
        }
    } finally { $archive.Dispose() }
} finally { $stream.Dispose() }
Get-FileHash -LiteralPath $setup,$zip | ForEach-Object {
    "$($_.Hash)  $(Split-Path -Leaf $_.Path)"
} | Set-Content -LiteralPath (Join-Path $release "SHA256SUMS-$version.txt") -Encoding ascii
Get-Content -LiteralPath (Join-Path $release "SHA256SUMS-$version.txt")
