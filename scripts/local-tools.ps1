# Optional, session-only environment for the portable build in this checkout.
$tools = Join-Path $PSScriptRoot '..\.tools'
if (!(Test-Path -LiteralPath "$tools\rust\bin\cargo.exe") -or !(Test-Path -LiteralPath "$tools\mingw64\bin\gcc.exe")) {
    throw "Portable toolchain missing. Use your standard Rust and C++ build tools instead."
}
$tools = (Resolve-Path -LiteralPath $tools).Path
$env:Path = "$tools\rust\bin;$tools\mingw64\bin;$env:Path"
$env:CARGO_HOME = "$tools\cargo"
$env:CARGO_BUILD_JOBS = "4"
