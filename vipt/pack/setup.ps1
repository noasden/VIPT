# Puts VIPT into a build, updates it there, or takes it out again. It only ever writes, moves or deletes
# VIPT's own files; the build's programs, saves, settings and other mods are not touched.
#   -Build <folder or .exe>   the build; asked for if left out
#   -Remove                   takes VIPT out; -Settings also forgets your VIPT settings
param([string]$Build='',[switch]$Remove,[switch]$Settings,[switch]$Yes)
$ErrorActionPreference='Stop'
$from=$PSScriptRoot
$version=(Get-Content "$from\version.txt" -TotalCount 1).Trim()
# Program, its name, and, where mods are loaded only after the graphics card is open, where the early loader goes:
# beside the program, or among the mods if some of those are loaded first.
$known=@(
  @('vodka.exe','VODKA',''),
  @('tequila.exe','Tequila Classic','winmm.dll'),
  @('vodka-continued.exe','vodka-continued',''),
  @('larp.exe','larp-more-better','mods\winmm.dll')
)
# The versions that VIPT was played with. Others may do as well: what VIPT needs it looks for by itself, and where
# it does not find all of it the game keeps its own picture. That is said before anything is written.
$tried=@{ 'VODKA'='0.9.2'; 'vodka-continued'='1.1.5'; 'Tequila Classic'='1.0.0'; 'larp-more-better'='0.9.1' }
$larp='329160E345C2B8D025B65918F0E7FD07BE59E6E6BE2550B690F10D418CC59810' # larp-more-better does not say its version: its larp_runtime.dll
function Stop-Here($why){ Write-Host ''; Write-Host $why -ForegroundColor Yellow; Write-Host 'Nothing was changed.'; exit 1 }
# An antivirus may read the file in the very moment it is written: not a reason to stop.
function Write-List($lines){
  for($k=1;;$k++){
    try { [IO.File]::WriteAllLines($list,[string[]]$lines,(New-Object Text.UTF8Encoding $true)); return }
    catch { if($k -ge 20){ throw }; Start-Sleep -Milliseconds 100 }
  }
}
function Get-Sum($path){ (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash }

# The build
if(!$Build){
  Add-Type -AssemblyName System.Windows.Forms
  $pick=New-Object System.Windows.Forms.FolderBrowserDialog
  $pick.Description='Pick the folder of your build (the one with vodka.exe, vodka-continued.exe, tequila.exe or larp.exe in it)'
  if($pick.ShowDialog() -ne 'OK'){ Stop-Here 'No folder was picked.' }
  $Build=$pick.SelectedPath
}
$Build=$Build.Trim('"').TrimEnd('\')
if(!(Test-Path -LiteralPath $Build)){ Stop-Here "Not found: $Build" }
# As Windows itself writes it: a running game is known by its path.
$Build=(Get-Item -LiteralPath $Build -Force).FullName.TrimEnd('\')
if(Test-Path -LiteralPath $Build -PathType Leaf){ $Build=Split-Path -LiteralPath $Build }
$here=@($known | Where-Object { Test-Path -LiteralPath "$Build\$($_[0])" })
if($here.Count -eq 0){ Stop-Here "No build that VIPT knows is in $Build.`nIt has to be the folder with vodka.exe, tequila.exe, vodka-continued.exe or larp.exe in it." }
# vodka-continued is put over a VODKA folder, whose old program may still be there.
if($here.Count -eq 2 -and $here[0][0] -eq 'vodka.exe' -and $here[1][0] -eq 'vodka-continued.exe'){ $here=@(,$here[1]) }
if($here.Count -gt 1){ Stop-Here "More than one build is in $Build : $(($here | ForEach-Object { $_[1] }) -join ', ')." }
$exe,$name,$early=$here[0]
# What the program says of itself: its version, and whether path tracing is inside already.
$bytes=[IO.File]::ReadAllBytes("$Build\$exe"); $text=[Text.Encoding]::GetEncoding(28591).GetString($bytes); $bytes=$null
$inside=$text.Contains('VODKA_PT_OUT'); $is=''
if($text -match 'VODKA-BUILD-ID:(continued-)?([0-9][0-9A-Za-z.\-]{0,20});'){ $is=$Matches[2]; if($Matches[1]){ $name='vodka-continued' } }
elseif($name -eq 'Tequila Classic' -and $text -match 'TEQUILA v([0-9]+\.[0-9]+\.[0-9]+)'){ $is=$Matches[1] }
elseif($name -eq 'larp-more-better' -and (Test-Path -LiteralPath "$Build\larp_runtime.dll") -and (Get-Sum "$Build\larp_runtime.dll") -eq $larp){ $is=$tried[$name] }
# vodka-continued marks its program with a commit, and says its version in the file's properties. Since 1.1.4 it has
# path tracing of its own inside, off by default: that is no older VIPT. Where it is turned on, F1 says so.
if($name -eq 'vodka-continued' -or $text.Contains('vodka-continued.exe')){
  $name='vodka-continued'; $inside=$false
  if(!$is){ $is="$((Get-Item -LiteralPath "$Build\$exe" -Force).VersionInfo.ProductVersion)".Trim() }
}
$text=$null
$running=@(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq "$Build\$exe" })
if($running){ Stop-Here "$name is running. Close the game first." }
$mods="$Build\mods"; $own="$mods\VIPT"; $list="$own\installed.txt"
# What an installation of ours put there: path from the build's folder, and what it was.
$had=@{}
if(Test-Path -LiteralPath $list){ Get-Content -LiteralPath $list | ForEach-Object { $s,$p=$_ -split '  ',2; if($p -and $s.Length -eq 64){ $had[$p]=$s } } }
# Every version of ours says so in its own words.
function Test-Ours($path){
  $sum=Get-Sum $path
  if($had.Values -contains $sum){ return $true }
  $what=(Get-Item -LiteralPath $path).VersionInfo
  $what.ProductName -eq 'VIPT'
}
# An update that was cut short: each file is either still the one before, or has its copy beside it.
function Repair-Cut($paths){
  $cut=$false
  foreach($p in $paths){
    $at="$Build\$p"
    if(Test-Path -LiteralPath "$at.vipt-old"){ $cut=$true; if(Test-Path -LiteralPath $at){ Remove-Item -LiteralPath "$at.vipt-old" -Force } else { Move-Item -LiteralPath "$at.vipt-old" -Destination $at } }
    if(Test-Path -LiteralPath "$at.vipt-new"){ $cut=$true; Remove-Item -LiteralPath "$at.vipt-new" -Force }
  }
  $cut
}
$files=[ordered]@{ 'mods\vipt.dll'='vipt.dll' }
if($early){ $files[$early]='winmm.dll' }

if($Remove){
  $all=@($files.Keys)+@($had.Keys | Where-Object { $_ -ne 'mods\' })+@('winmm.dll') | Select-Object -Unique
  $null=Repair-Cut $all
  $gone=0; $kept=@()
  foreach($p in $all){
    $at="$Build\$p"
    if(!(Test-Path -LiteralPath $at)){ continue }
    if(Test-Ours $at){ Remove-Item -LiteralPath $at -Force; $gone++ } else { $kept+=$p }
  }
  if(Test-Path -LiteralPath $own){
    foreach($f in 'installed.txt','log.txt','builds.txt','request.txt','size.txt','frames-tried.txt','settings.new'){ if(Test-Path -LiteralPath "$own\$f"){ Remove-Item -LiteralPath "$own\$f" -Force } }
    if($Settings){ foreach($f in 'settings.txt','settings.unreadable.txt'){ if(Test-Path -LiteralPath "$own\$f"){ Remove-Item -LiteralPath "$own\$f" -Force } } }
    if(!(Get-ChildItem -LiteralPath $own -Force)){ Remove-Item -LiteralPath $own }
  }
  if((Test-Path -LiteralPath $mods) -and !(Get-ChildItem -LiteralPath $mods -Force) -and $had.ContainsKey('mods\')){ Remove-Item -LiteralPath $mods }
  if($gone){ Write-Host "VIPT was taken out of $name." -ForegroundColor Green } else { Write-Host "VIPT was not in $name." }
  if(Test-Path -LiteralPath "$own\settings.txt"){ Write-Host "Your VIPT settings are kept in $own (delete that folder if you do not want them)." }
  foreach($p in $kept){ Write-Host "Left as it is, it is not one of VIPT's: $p" -ForegroundColor Yellow }
  exit 0
}

# What came with this archive, whole?
foreach($line in Get-Content -LiteralPath "$from\sums.txt"){
  $s,$p=$line -split '  ',2
  if(!(Test-Path -LiteralPath "$from\$p")){ Stop-Here "This archive is not complete, $p is missing. Extract the whole zip again." }
  if((Get-Sum "$from\$p") -ne $s){ Stop-Here "$p is damaged. Download the zip again." }
}
# A build with path tracing inside already would do it twice.
if($inside){ Stop-Here "This $name has VIPT built in (version 0.3 or before). Use an original $name instead." }
foreach($p in $files.Keys){
  if((Test-Path -LiteralPath "$Build\$p") -and !(Test-Ours "$Build\$p")){
    Stop-Here "$Build\$p belongs to something else (another mod?). VIPT needs that name: move it away first, or leave VIPT out."
  }
}
Write-Host "VIPT $version for $name$(if($is){ " $is" }), in $Build"
if($is -ne $tried[$name]){
  $which=if($is){ "This is $name $is." } else { "This $name does not say which version it is, or it is another one." }
  Write-Host "$which VIPT was played with $name $($tried[$name]). It may do, or not find all it needs: then the game keeps its own picture, and mods\VIPT\log.txt says why." -ForegroundColor Yellow
}
Write-Host "It adds: $($files.Keys -join ', '), and the folder mods\VIPT for its settings. No file of $name is changed."
if(!$Yes){ if((Read-Host 'Go on? (y/n)') -notmatch '^[yY]'){ Stop-Here 'Stopped.' } }
$new=!(Test-Path -LiteralPath $mods)
if(Repair-Cut @($files.Keys)){ Write-Host 'The last installation was cut short. This one starts from what was there before it.' }
$null=New-Item -ItemType Directory -Force -Path $own
$before=if(Test-Path -LiteralPath $list){ [IO.File]::ReadAllBytes($list) }
$put=@()
# First everything beside its place, then each in one go, the one before kept until all are there.
try {
  foreach($p in $files.Keys){
    Copy-Item -LiteralPath "$from\$($files[$p])" -Destination "$Build\$p.vipt-new" -Force
    if((Get-Sum "$Build\$p.vipt-new") -ne (Get-Sum "$from\$($files[$p])")){ throw 'the disk may be full' }
  }
  $lines=@($files.Keys | ForEach-Object { "$(Get-Sum "$Build\$_.vipt-new")  $_" })
  if($new -or $had.ContainsKey('mods\')){ $lines+=('0'*64)+'  mods\' }
  # (With what was there before: whichever of the two an interruption leaves is known as ours.)
  Write-List ($lines+@($had.Keys | Where-Object { $_ -ne 'mods\' } | ForEach-Object { "$($had[$_])  $_" }))
  foreach($p in $files.Keys){
    $at="$Build\$p"; $was=Test-Path -LiteralPath $at
    if($was){ Move-Item -LiteralPath $at -Destination "$at.vipt-old" -Force }
    $put+=,@($at,$was)
    Move-Item -LiteralPath "$at.vipt-new" -Destination $at
  }
} catch {
  $why=$_.Exception.Message
  # Back to how it was.
  foreach($x in $put){ if(Test-Path -LiteralPath $x[0]){ Remove-Item -LiteralPath $x[0] -Force }; if($x[1]){ Move-Item -LiteralPath "$($x[0]).vipt-old" -Destination $x[0] } }
  foreach($p in $files.Keys){ if(Test-Path -LiteralPath "$Build\$p.vipt-new"){ Remove-Item -LiteralPath "$Build\$p.vipt-new" -Force } }
  if($before){ [IO.File]::WriteAllBytes($list,$before) } elseif(Test-Path -LiteralPath $list){ Remove-Item -LiteralPath $list -Force }
  foreach($d in $own,$mods){ if(($d -ne $mods -or $new) -and (Test-Path -LiteralPath $d) -and !(Get-ChildItem -LiteralPath $d -Force)){ Remove-Item -LiteralPath $d } }
  Stop-Here "Could not write to $Build : $why`nIs the game or its launcher still open, or an antivirus holding a file? What was there before is back."
}
foreach($p in $files.Keys){ if(Test-Path -LiteralPath "$Build\$p.vipt-old"){ Remove-Item -LiteralPath "$Build\$p.vipt-old" -Force } }
Write-List $lines
Write-Host ''
Write-Host "Done. Start $name as you always do." -ForegroundColor Green
Write-Host 'In its settings (F10): Upscaler = DLSS, Ray Reconstruction = on.'
Write-Host 'In the game: F1 opens the VIPT menu, F4 turns path tracing on and off.'
