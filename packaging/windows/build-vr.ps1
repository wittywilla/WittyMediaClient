# Builds the headset app for Windows x86-64 as a portable folder and its zip, unsigned:
#   build-vr.ps1 [-Out <folder>] [-Msys <MSYS2 folder>] [-FFmpeg <built ffmpeg-min folder>]
# Needs what build.ps1 needs. FFmpeg's DLLs go beside the program, and Khronos' own OpenXR loader DLL: its static
# library is built against the dynamic C runtime and can't be linked into an app that has the runtime inside it
# (crates/witty-xr/Cargo.toml). Without -FFmpeg (or FFMPEG_DIR) FFmpeg is built here.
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
# No folder under the home folder goes into what is built: FFmpeg and cargo's downloads are kept beside it, and C code
# names its sources by where they are.
$neutral = Join-Path $env:ProgramData 'witty-build'
if (-not $env:CARGO_HOME) { $env:CARGO_HOME = Join-Path $neutral 'cargo' }
if (-not $FFmpeg) {
  $folder = Join-Path $neutral 'ffmpeg'
  Run "bash scripts/ffmpeg.sh '$(Unix $folder)' >/dev/null"
  $FFmpeg = Join-Path $folder 'ffmpeg-min'
}
$env:FFMPEG_DIR = $FFmpeg
if (-not $env:LIBCLANG_PATH) { $env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin' }
# cargo writes its progress to stderr, which Windows PowerShell would take for a failure.
$ErrorActionPreference = 'Continue'
# Keeps this PC's folders out of the program. The later of two that match wins. The C runtime flag is
# .cargo/config.toml's, which the variable would replace.
$flags = @('-C', 'target-feature=+crt-static', "--remap-path-prefix=$HOME=/home",
  "--remap-path-prefix=$($env:CARGO_HOME)=/cargo", "--remap-path-prefix=$((Get-Location).Path)=/build")
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
cargo build --locked --release --target x86_64-pc-windows-msvc -p witty-xr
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
# Khronos' loader (Apache-2.0 OR MIT), one version, checked. It has the C runtime inside it.
$loader = '1.1.65'
$sha256 = '859d7de35b7a968112db770b09ed8bddeed3cb16fd8ae070643a857676bea6fd'
$cache = Join-Path $HOME '.witty-packaging'
New-Item -ItemType Directory -Force $cache | Out-Null
$archive = Join-Path $cache "openxr_loader_windows-$loader.zip"
if (-not (Test-Path $archive) -or (Get-FileHash $archive -Algorithm SHA256).Hash -ne $sha256) {
  Invoke-WebRequest -UseBasicParsing -OutFile $archive "https://github.com/KhronosGroup/OpenXR-SDK-Source/releases/download/release-$loader/openxr_loader_windows-$loader.zip"
  if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $sha256) { throw 'The OpenXR loader is not the pinned file.' }
}
$unpacked = Join-Path $cache "openxr-loader-$loader"
if (Test-Path $unpacked) { Remove-Item -Recurse -Force $unpacked }
Expand-Archive $archive $unpacked
Copy-Item (Join-Path $unpacked 'x64\bin\openxr_loader.dll') $dist
Copy-Item (Join-Path $unpacked 'share\doc\openxr\LICENSE') (Join-Path $dist 'openxr-loader-LICENSE.txt')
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
# Nothing is packed while a file holds this PC's home folder or user name (also its short form), in either text
# encoding.
$short = Split-Path -Leaf (New-Object -ComObject Scripting.FileSystemObject).GetFolder($HOME).ShortPath
$needles = @($HOME, $HOME.Replace('\', '/'))
if ($short -like '*~*') { $needles += $short }
# wittywilla is also the project's own public name, in its links and NOTICE: there only the folder gives the user away.
if ($env:USERNAME -eq 'wittywilla') { $needles += "Users\$env:USERNAME", "Users/$env:USERNAME" }
elseif ($env:USERNAME.Length -ge 5 -and $env:USERNAME -ne 'runneradmin') { $needles += $env:USERNAME }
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
$zip = Join-Path $Out "$name.zip"
Compress-Archive -Force -Path $dist -DestinationPath $zip
Get-ChildItem $Out -File | ForEach-Object { '{0}  {1:N0} bytes' -f $_.Name, $_.Length }
