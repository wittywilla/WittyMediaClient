# Builds the release app for Windows x86-64 and its packages, unsigned: build.ps1 [-Out <folder>] [-Msys <MSYS2 folder>]
# Needs Rust with MSVC's tools, LLVM (libclang, for the FFmpeg bindings) and MSYS2 (FFmpeg and NSIS; MSYS2's own signed
# packages give the compiler and makensis). WITTY_VERSION as for any build. FFmpeg's DLLs go inside; nothing is for a
# user to install.
param(
  [string]$Out = 'dist',
  [string]$Msys = 'C:\msys64',
  [string]$FFmpeg = (Join-Path $HOME '.witty-ffmpeg')
)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$env:MSYSTEM = 'MINGW64'
$env:CHERE_INVOKING = '1'
function Unix([string]$path) { & "$Msys\usr\bin\cygpath.exe" -u $path }
function Run([string]$line) {
  # Progress on stderr is no failure: the exit code says.
  $ErrorActionPreference = 'Continue'
  & "$Msys\usr\bin\bash.exe" -lc $line
  if ($LASTEXITCODE) { throw "Failed: $line" }
}
Run 'pacman -S --needed --noconfirm --noprogressbar git mingw-w64-x86_64-nsis >/dev/null'
Run "bash scripts/ffmpeg.sh '$(Unix $FFmpeg)' >/dev/null"
$ff = Join-Path $FFmpeg 'ffmpeg-min'
$env:FFMPEG_DIR = $ff
if (-not $env:LIBCLANG_PATH) { $env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin' }
# cargo writes its progress to stderr, which Windows PowerShell would take for a failure.
$ErrorActionPreference = 'Continue'
# Keeps this PC's folders, and the user name in them, out of the program. The later of two that match wins. The C
# runtime flag is .cargo/config.toml's, which the variable would replace.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$flags = @('-C', 'target-feature=+crt-static', "--remap-path-prefix=$HOME=/home",
  "--remap-path-prefix=$cargoHome=/cargo", "--remap-path-prefix=$((Get-Location).Path)=/build")
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
cargo build --locked --release -p witty-client
if ($LASTEXITCODE) { throw 'The build failed.' }
$ErrorActionPreference = 'Stop'
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$built = Join-Path $target 'release'
$version = (Select-String -Path (Join-Path $built 'witty-version.env') -Pattern "^APP_VERSION='(.*)'").Matches[0].Groups[1].Value
$dist = Join-Path $Out 'app'
if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item (Join-Path $built 'witty-client.exe') $dist
Run "bash scripts/bundle-ffmpeg.sh '$(Unix $ff)' '$(Unix (Join-Path $dist 'witty-client.exe'))'"
# Everything it loads is Windows' own or beside it.
$objdump = "$Msys\mingw64\bin\objdump.exe"
$here = (Get-ChildItem $dist -Filter *.dll).Name
foreach ($file in Get-ChildItem $dist -Include *.exe, *.dll -Recurse) {
  $needs = & $objdump -p $file.FullName | Select-String 'DLL Name: (.*)' | ForEach-Object { $_.Matches[0].Groups[1].Value.Trim() }
  foreach ($dll in $needs) {
    if ($here -contains $dll -or $dll -like 'api-ms-win-*' -or $dll -like 'ext-ms-win-*') { continue }
    if ($dll -match '^(vcruntime|msvcp|libgcc|libstdc|libwinpthread|libc\+\+|libunwind)' -or -not (Test-Path "$env:SystemRoot\System32\$dll")) {
      throw "$($file.Name) needs $dll, which is not part of Windows and not in the package."
    }
  }
}
$started = Start-Process (Join-Path $dist 'witty-client.exe') --version -Wait -PassThru
if ($started.ExitCode) { throw "witty-client.exe --version ended with $($started.ExitCode)" }
# Nothing is packed while a file holds this PC's home folder or user name, in either text encoding.
$needles = @($HOME, $HOME.Replace('\', '/'))
# The user name only as a folder of a path: alone it can be the project's own public name too.
$needles += "Users\$env:USERNAME\", "Users/$env:USERNAME/"
$latin = [Text.Encoding]::GetEncoding(28591)
foreach ($file in Get-ChildItem $dist -File -Recurse) {
  $bytes = $latin.GetString([IO.File]::ReadAllBytes($file.FullName))
  foreach ($needle in $needles) {
    $wide = $latin.GetString([Text.Encoding]::Unicode.GetBytes($needle))
    if ($bytes.IndexOf($needle, [StringComparison]::OrdinalIgnoreCase) -ge 0 -or $bytes.Contains($wide)) {
      throw "$($file.Name) holds this computer's home folder or user name; nothing is packed."
    }
  }
}
$zip = Join-Path $Out "wittymediaclient-$version-windows-x64.zip"
Compress-Archive -Force -Path "$dist\*", LICENSE, NOTICE -DestinationPath $zip
$setup = Join-Path $Out "wittymediaclient-$version-windows-x64-setup.exe"
& "$Msys\mingw64\bin\makensis.exe" -V2 "-DVERSION=$version" "-DDIST=$dist" "-DOUT=$setup" packaging\windows\installer.nsi
if ($LASTEXITCODE) { throw 'makensis failed.' }
Get-ChildItem $Out -File | ForEach-Object { '{0}  {1:N0} bytes' -f $_.Name, $_.Length }
