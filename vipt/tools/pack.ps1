# Makes the two archives of a version: the player's, and the source of this repository as it was last committed.
#   -Vipt, -Early   the built libraries (vipt.dll, winmm.dll)   -Out   where to put them
param([Parameter(Mandatory)][string]$Vipt,[Parameter(Mandatory)][string]$Early,[Parameter(Mandatory)][string]$Out)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem
# Names in the zip with "/", as every system reads them (Compress-Archive of Windows writes "\").
function Write-Zip($folder,$to){
  $zip=[IO.Compression.ZipFile]::Open($to,'Create'); $from=(Split-Path $folder).Length+1
  try { Get-ChildItem -LiteralPath $folder -Recurse -File -Force | Sort-Object FullName | ForEach-Object { $null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$_.FullName,$_.FullName.Substring($from).Replace('\','/'),'Optimal') } }
  finally { $zip.Dispose() }
}
$here=Split-Path $PSScriptRoot; $version=(Select-String -LiteralPath "$here\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$name="VIPT-Mod-$version"; $work="$Out\$name"
if(Test-Path $work){ throw "$work is there already" }
$null=New-Item -ItemType Directory -Force "$work\files"
Copy-Item "$here\pack\Install VIPT.cmd","$here\pack\Remove VIPT.cmd" $work
(Get-Content "$here\pack\README.txt" -Raw).Replace('@VERSION@',$version) -replace "(?<!`r)`n","`r`n" | Set-Content -NoNewline -Encoding utf8 "$work\README.txt"
Copy-Item "$here\LICENSE" "$work\LICENSE.txt"
Copy-Item $Vipt "$work\files\vipt.dll"; Copy-Item $Early "$work\files\winmm.dll"; Copy-Item "$here\pack\setup.ps1" "$work\files\setup.ps1"
Set-Content -Encoding ascii "$work\files\version.txt" $version
'vipt.dll','winmm.dll' | ForEach-Object { "$((Get-FileHash "$work\files\$_" -Algorithm SHA256).Hash)  $_" } | Set-Content -Encoding ascii "$work\files\sums.txt"
Write-Zip $work "$Out\$name.zip"
$top=(git -C $here rev-parse --show-toplevel); if(!$top){ throw 'not in a git repository: no source archive' }
git -C $top archive --format=zip --prefix="$name-source/" -o "$((Resolve-Path $Out).Path)\$name-source.zip" HEAD
if($LASTEXITCODE){ throw 'git archive failed' }
Get-ChildItem $Out -Filter "$name*.zip" | ForEach-Object { "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash)  $($_.Name)  $($_.Length)" }
