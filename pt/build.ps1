# Builds VODKA with the path tracing from this repository: the shaders, then the program.
#   pt\build.ps1              the standard build. Result: target\pt\release\vodka.exe
#   pt\build.ps1 -Big         more than 2.1 million pixels per frame (DLAA at 1440p, DLSS Quality at 4K): target\pt-big\release\vodka.exe
#   -Release                  optimised like VODKA's own releases. Takes much longer; pt\package.ps1 uses it
#   -ShadersOnly, -RustOnly   only one of the two halves
# Needs Rust 1.98.1 (rustup picks it by itself), the C++ tools of Visual Studio and the Windows SDK (dxc.exe).
param([switch]$Big,[switch]$Release,[switch]$ShadersOnly,[switch]$RustOnly,[switch]$Check,[switch]$Offline,
      [int]$Threads=[Environment]::ProcessorCount,[string]$Target='',[string]$Dxc='',
      [string]$Rust='') # a folder with cargo\ and toolchains\, for a Rust that is not installed the usual way
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot
if(!$Target){$Target=Join-Path $repo $(if($Big){'target\pt-big'}else{'target\pt'})}
if(!$Dxc){$Dxc=Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\dxc.exe" -ErrorAction SilentlyContinue | Sort-Object FullName | Select-Object -Last 1 -ExpandProperty FullName}
if(!$Dxc){throw 'dxc.exe was not found: install the Windows SDK, or give its path with -Dxc.'}
if(!$RustOnly){
  & "$PSScriptRoot\shaders.ps1" -Dxc $Dxc -Big:$Big
  if($LASTEXITCODE){exit 1}
}
if($ShadersOnly){exit 0}
if($Rust){
  $env:CARGO_HOME="$Rust\cargo"; $env:RUSTUP_HOME="$Rust\toolchains"
  $env:PATH="$Rust\toolchains\toolchains\1.98.1-x86_64-pc-windows-msvc\bin;$env:PATH"
}
if(!(Get-Command cargo -ErrorAction SilentlyContinue)){throw 'cargo was not found: install Rust from https://rustup.rs.'}
$env:CARGO_TARGET_DIR=$Target; $env:DXC=$Dxc; $env:PATH="$(Split-Path $Dxc);$env:PATH"
$env:CARGO_PROFILE_RELEASE_DEBUG='0'
$env:CARGO_PROFILE_RELEASE_LTO=$(if($Release){'fat'}else{'off'})
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS=$(if($Release){'1'}else{'12'})
# The processor VODKA asks for, and no folder name of this PC in the program.
$home_=if($env:CARGO_HOME){$env:CARGO_HOME}else{Join-Path $env:USERPROFILE '.cargo'}
$env:CARGO_ENCODED_RUSTFLAGS=@('-C','target-cpu=x86-64-v3',"--remap-path-prefix=$home_=cargo","--remap-path-prefix=$repo=vodka") -join [char]31
$version=(Select-String -Path "$repo\apps\larp\Cargo.toml" -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$env:VODKA_BUILD_ID="$version-pt"
if($Big){$env:VODKA_PT_BIG='1'}else{Remove-Item Env:VODKA_PT_BIG -ErrorAction SilentlyContinue}
[Diagnostics.Process]::GetCurrentProcess().PriorityClass='BelowNormal'
$ErrorActionPreference='Continue'
$null=New-Item -ItemType Directory -Force $Target
$log="$Target\build.txt"
Push-Location $repo
cmd /c "cargo $(if($Check){'check'}else{'build'}) --release --locked$(if($Offline){' --offline'}) -p larp --bin vodka -j $Threads > ""$log"" 2>&1"
$code=$LASTEXITCODE
Pop-Location
Get-Content $log -Tail 16
if(!$code -and !$Check){Write-Host "Result: $Target\release\vodka.exe"}
exit $code
