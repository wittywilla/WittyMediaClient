# Builds the headset app for Windows x86-64 as a portable folder and its zip, unsigned:
#   build-vr.ps1 [-Out <folder>] [-Msys <MSYS2 folder>] [-FFmpeg <built ffmpeg-min folder>]
# Needs what build.ps1 needs, and CMake (the one in Visual Studio's build tools will do): Khronos' OpenXR loader is
# built from its source into the program. FFmpeg's DLLs go beside it. Without -FFmpeg (or FFMPEG_DIR) it is built here.
# No installer: installer.nsi is written for the desktop app's name, file types and links.
param(
  [string]$Out = 'dist',
  [string]$Msys = 'C:\msys64',
  [string]$FFmpeg = $env:FFMPEG_DIR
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
if (-not $FFmpeg) {
  $folder = Join-Path $HOME '.witty-ffmpeg'
  Run "bash scripts/ffmpeg.sh '$(Unix $folder)' >/dev/null"
  $FFmpeg = Join-Path $folder 'ffmpeg-min'
}
$env:FFMPEG_DIR = $FFmpeg
if (-not $env:LIBCLANG_PATH) { $env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin' }
if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) {
  $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
  $found = & $vswhere -latest -products * -find 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe' | Select-Object -First 1
  if (-not $found) { throw 'CMake is not installed.' }
  $env:PATH = "$(Split-Path $found);$env:PATH"
}
# cargo writes its progress to stderr, which Windows PowerShell would take for a failure.
$ErrorActionPreference = 'Continue'
cargo build --release --target x86_64-pc-windows-msvc -p witty-xr --features built-in-loader
if ($LASTEXITCODE) { throw 'The build failed.' }
$ErrorActionPreference = 'Stop'
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$built = Join-Path $target 'x86_64-pc-windows-msvc\release'
$version = (Select-String -Path (Join-Path $built 'witty-version.env') -Pattern "^APP_VERSION='(.*)'").Matches[0].Groups[1].Value
$name = "wittymediaclient-vr-$version-windows-x64"
$dist = Join-Path $Out $name
if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item (Join-Path $built 'witty-media-vr.exe'), LICENSE, NOTICE $dist
Copy-Item "$FFmpeg\bin\av*.dll", "$FFmpeg\bin\sw*.dll" $dist
# The MinGW runtime libraries FFmpeg's DLLs need, when its build has any (scripts/ffmpeg.sh).
if (Test-Path "$FFmpeg\runtime\*.dll") { Copy-Item "$FFmpeg\runtime\*.dll" $dist }
# Everything it loads is Windows' own or beside it.
$objdump = "$Msys\mingw64\bin\objdump.exe"
if (-not (Test-Path $objdump)) { $objdump = 'C:\Program Files\LLVM\bin\llvm-objdump.exe' }
$here = (Get-ChildItem $dist -Filter *.dll).Name
foreach ($file in Get-ChildItem $dist -Include *.exe, *.dll -Recurse) {
  $needs = & $objdump -p $file.FullName | Select-String -CaseSensitive 'DLL Name: (.*)' | ForEach-Object { $_.Matches[0].Groups[1].Value.Trim() }
  foreach ($dll in $needs) {
    if ($here -contains $dll -or $dll -like 'api-ms-win-*' -or $dll -like 'ext-ms-win-*') { continue }
    if ($dll -match '^(vcruntime|msvcp|libgcc|libstdc|libwinpthread|libc\+\+|libunwind)' -or -not (Test-Path "$env:SystemRoot\System32\$dll")) {
      throw "$($file.Name) needs $dll, which is not part of Windows and not in the package."
    }
  }
}
$started = Start-Process (Join-Path $dist 'witty-media-vr.exe') --version -Wait -PassThru
if ($started.ExitCode) { throw "witty-media-vr.exe --version ended with $($started.ExitCode)" }
$zip = Join-Path $Out "$name.zip"
Compress-Archive -Force -Path $dist -DestinationPath $zip
Get-ChildItem $Out -File | ForEach-Object { '{0}  {1:N0} bytes' -f $_.Name, $_.Length }
