param(
    [switch]$Debug
)

$ErrorActionPreference = "Stop"

# Ensure rustup self-contained MinGW binutils (dlltool.exe) is on PATH when using windows-gnu.
$gnuSelfContained = Join-Path $env:USERPROFILE ".rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained"
if (Test-Path $gnuSelfContained) {
    $env:PATH = "$gnuSelfContained;$env:PATH"
}

if ($Debug) {
    cargo run -p jirush-app
} else {
    cargo run --release -p jirush-app
}
