# Tries the launcher in the home of a made-up player: first with options, then with a double-click and questions.
# The game, its programs and the downloads are stand-ins: nothing is started, nothing leaves target\launcher-test.
#   pt\tests\launcher.ps1            a stand-in pack made from pt\launcher
#   pt\tests\launcher.ps1 -Pack x    a real pack, already extracted (its files are put back as they were)
param([string]$Pack='')
$ErrorActionPreference='Stop'
$repo=Split-Path (Split-Path $PSScriptRoot)
$r="$repo\target\launcher-test"; if(Test-Path -LiteralPath $r){Remove-Item -Recurse -Force -LiteralPath $r}
$tag=[regex]::Match((Get-Content "$repo\pt\launcher\launch.ps1" -Raw),"\`$tag='([^']+)'").Groups[1].Value
$standIn=!$Pack
if($standIn){
    $Pack="$r\pack"
    foreach($d in 'versions','vodka-0.9.2\shader-replace','vodka-0.9.2\scripts'){New-Item -ItemType Directory -Force "$Pack\$d"|Out-Null}
    Copy-Item "$repo\pt\launcher\*" $Pack
    Set-Content "$Pack\versions\vodka-pt-$tag.exe" 'standard';Set-Content "$Pack\versions\vodka-pt-$tag-large.exe" 'large'
    Set-Content "$Pack\vodka-0.9.2\bindings.ini" 'Sensitivity = 1'
}
# In place of the script that downloads: it notes what it was asked, and makes the files that are not there.
$getter="$Pack\vodka-0.9.2\scripts\get-runtimes.ps1";$real=if(Test-Path -LiteralPath $getter){Get-Content -LiteralPath $getter -Raw}else{''}
Set-Content -LiteralPath $getter -Encoding ASCII 'param([string]$Destination,[string[]]$Components)
$global:got="$Components"
foreach($f in "dlss\nvngx_dlss.dll","dlss\nvngx_dlssd.dll","D3D12\D3D12Core.dll","SDL3.dll"){if(!(Test-Path "$Destination\$f")){New-Item -ItemType Directory -Force (Split-Path "$Destination\$f")|Out-Null;Set-Content "$Destination\$f" "downloaded"}}'
foreach($d in 'local\larp','roaming\app.skuza.vodka','game','VODKA 0.9.1','data\7952987A\saves','cache\shaders\00'){New-Item -ItemType Directory -Force "$r\$d"|Out-Null}
foreach($f in 'dlss\nvngx_dlss.dll','D3D12\D3D12Core.dll','SDL3.dll'){New-Item -ItemType Directory -Force (Split-Path "$r\VODKA 0.9.1\$f")|Out-Null;Set-Content "$r\VODKA 0.9.1\$f" 'from their VODKA'}
Set-Content "$r\game\game_scarlett_master.exe" 'fake'; Set-Content "$r\VODKA 0.9.1\vodka.exe" 'fake'; Set-Content "$r\VODKA 0.9.1\bindings.ini" 'Sensitivity = 0.2'
Set-Content "$r\data\7952987A\saves\a.sav" 'save'
$theirs="[picture]`r`nupscaler = dlss`r`nupscaler_mode = balanced`r`nframe_generation = 4x`r`nray_reconstruction = on`r`nraw_reflections = on`r`nneural_rendering = on`r`nhdr = on`r`nglobal_illumination_quality = ultra`r`nlocal_shadow_quality = ultra`r`nmotion_blur = on`r`ncrowd_density = 100%`r`nmenu_key = f2`r`nrt_local_shadows = on`r`n"
[IO.File]::WriteAllText("$r\data\7952987A\settings.ini",$theirs)
$lc="$r\roaming\app.skuza.vodka\launcher-config.json"
@{paths=@{gameDir="$r\game";larpExe="$r\VODKA 0.9.1\vodka.exe";dataDir="$r\data";cacheDir="$r\cache";bindings='';shaderReplace='';modsDir=''}}|ConvertTo-Json|Set-Content $lc -Encoding UTF8
$env:LOCALAPPDATA="$r\local";$env:APPDATA="$r\roaming"
$global:open=0;$global:asked=@();$global:answers=New-Object Collections.Queue;$global:started=$null;$global:picks=New-Object Collections.Queue
function global:Get-Process{if($global:open -gt 0){$global:open--;'vodka'}}
function global:Read-Host($p){$global:asked+="$p";if(!$global:answers.Count){throw "QUESTION WITHOUT AN ANSWER : $p"};$global:answers.Dequeue()}
function global:Start-Process($FilePath,$WorkingDirectory,$ArgumentList,$RedirectStandardOutput,$RedirectStandardError,[switch]$PassThru){
    $global:started=@{exe=$FilePath;dir=$WorkingDirectory;args="$ArgumentList";data=$env:LARP_DATA_DIR;cache=$env:LARP_CACHE_DIR;res=$env:LARP_RESOLUTION;log=$RedirectStandardError}
    Set-Content $RedirectStandardError 'x INFO PT full: first frame second=false'
    $o=New-Object PSObject -Property @{Handle=1;Id=4242;HasExited=$false;ExitCode=0};$o|Add-Member ScriptMethod WaitForExit {param($n) $false} -PassThru
}
function global:New-Object{param([Parameter(Position=0)]$TypeName,[Parameter(Position=1)]$ArgumentList,$Property)
    if("$TypeName" -match 'FileDialog|FolderBrowser'){$p=$global:picks.Dequeue();$o=[pscustomobject]@{Title='';Filter='';Description='';ShowNewFolderButton=$true;FileName=$p;SelectedPath=$p};return $o|Add-Member ScriptMethod ShowDialog {'OK'} -PassThru}
    Microsoft.PowerShell.Utility\New-Object @PSBoundParameters}
$h0=(Get-FileHash "$r\data\7952987A\settings.ini").Hash
$ini="$Pack\data\7952987A\settings.ini";$bad=0;$ok=0
function Expect($what,$t){if($t){$script:ok++}else{$script:bad++};Write-Host "$(if($t){'OK   '}else{'FAILED '}) $what"}
function Read-Settings{[IO.File]::ReadAllText($ini)}
function Is-Program($end){(Get-FileHash "$Pack\vodka-0.9.2\vodka.exe").Hash -eq (Get-FileHash "$Pack\versions\vodka-pt-$tag$end.exe").Hash}
function Read-Config{Get-Content "$Pack\config.json" -Raw|ConvertFrom-Json}
function Start-Pack([string[]]$answers,[hashtable]$with=@{}){$global:asked=@();$global:started=$null;$global:answers.Clear();foreach($a in $answers){$global:answers.Enqueue($a)};$global:LASTEXITCODE=0;$script:out=(& "$Pack\launch.ps1" @with *>&1|Out-String);$script:code=$global:LASTEXITCODE}
function Clear-Pack{foreach($x in 'config.json','data','settings-backup','logs','vodka-0.9.2\vodka.exe','vodka-0.9.2\bindings-copied.txt','vodka-0.9.2\runtimes-verified.txt','vodka-0.9.2\dlss','vodka-0.9.2\D3D12','vodka-0.9.2\SDL3.dll','vodka-0.9.1'){if(Test-Path -LiteralPath "$Pack\$x"){Remove-Item -Recurse -Force -LiteralPath "$Pack\$x"}}}
Clear-Pack
Start-Pack @() @{Check=$true}
Write-Host $out
Expect '-Check writes nothing' ($code -eq 0 -and !(Test-Path -LiteralPath "$Pack\data") -and !(Test-Path -LiteralPath "$Pack\config.json") -and !(Test-Path -LiteralPath "$Pack\settings-backup") -and $out -match 'nothing was written')
Expect 'it says what comes from their VODKA and what has to be downloaded' ($out -match '3 to copy from your VODKA' -and $out -match 'download from their makers: NVIDIA DLSS Ray Reconstruction \(about 47 MB\)')
Start-Pack @() @{Install=$true;Resolution='2560x1440'}
$t=Read-Settings;$c=Read-Config
Expect 'their own settings never touched' ((Get-FileHash "$r\data\7952987A\settings.ini").Hash -eq $h0)
Expect 'their settings backed up, byte for byte' ((Get-FileHash "$($c.settings_before)\settings.ini").Hash -eq $h0)
foreach($x in 'global_illumination_quality = medium','reflection_quality = low','directional_shadow_quality = low','shadow_soft_shadows = low','local_shadow_quality = low','ray_reconstruction = off','raw_reflections = default','neural_rendering = default','rt_local_shadows = default','motion_blur = off','menu_key = default','frame_generation = off','upscaler_mode = quality','upscaler_sharpening = 0.3','texture_sharpness = sharp','hdr = on','crowd_density = 100%'){Expect $x ($t -match "(?m)^$([regex]::Escape($x))\s*$")}
Expect 'one line per setting' (!([regex]::Matches($t,'(?m)^(\w+) =')|Group-Object {$_.Groups[1].Value}|Where-Object Count -gt 1))
Expect 'key bindings, program and save in place' ((Get-Content "$Pack\vodka-0.9.2\bindings.ini" -Raw) -match '0\.2' -and (Get-FileHash "$Pack\vodka-0.9.2\vodka.exe").Hash -eq (Get-FileHash "$Pack\versions\vodka-pt-$tag.exe").Hash -and (Test-Path "$Pack\data\7952987A\saves\a.sav"))
Expect 'runtimes: their own copied, the missing one downloaded, all four checked' ((Get-Content "$Pack\vodka-0.9.2\dlss\nvngx_dlss.dll") -eq 'from their VODKA' -and (Get-Content "$Pack\vodka-0.9.2\dlss\nvngx_dlssd.dll") -eq 'downloaded' -and $global:got -eq 'DLSS DLSSRR D3D12 SDL3')
Expect '-Install starts nothing' ($null -eq $started)
Start-Pack @() @{MySettings=$true};Expect '-MySettings gives theirs back' ((Read-Settings) -match 'global_illumination_quality = ultra' -and (Read-Settings) -match 'raw_reflections = on' -and (Read-Config).settings -eq 'mine')
Start-Pack @() @{Install=$true};Expect 'and they stay' ((Read-Settings) -match 'global_illumination_quality = ultra')
Start-Pack @() @{PathTracingSettings=$true};Expect '-PathTracingSettings puts the others back' ((Read-Settings) -match 'global_illumination_quality = medium' -and (Read-Config).settings -eq '0.2.8')
Start-Pack @() @{Check=$true;Image='dlaa';Resolution='3840x2160'};Expect 'DLAA at 4K refused, clearly' ($code -eq 1 -and $out -match 'DLAA works up to 1440p')
Start-Pack @() @{Check=$true;Resolution='2000x1000'};Expect 'unknown resolution refused, clearly' ($code -eq 1 -and $out -match 'does not know the resolution')
Start-Pack @() @{Check=$true;Resolution='3840x2160'};Expect '4K: DLSS performance' ($code -eq 0 -and $out -match 'DLSS performance')
Start-Pack @() @{Check=$true;Resolution='3440x1440'};Expect 'ultrawide: DLSS balanced' ($out -match 'DLSS balanced')
$env:VODKA_X='1'
Write-Host "`n######## a first double-click, and only Enter pressed"
Clear-Pack;Start-Pack '','','',''
Write-Host $out
Expect 'first time: 3 questions and the download, all with a default' ($asked.Count -eq 4 -and $asked[-1] -match 'Ray Reconstruction' -and $code -eq 0)
Expect 'the game starts with the right program, folder and game' ($started -and $started.exe -eq "$Pack\vodka-0.9.2\vodka.exe" -and $started.dir -eq "$Pack\vodka-0.9.2" -and $started.args -match [regex]::Escape("run `"$r\game\game_scarlett_master.exe`" --console series-x"))
Expect 'on the copy of the save, with their shaders' ($started.data -eq "$Pack\data" -and $started.cache -eq "$r\cache" -and $started.res -eq (Read-Config).resolution)
Expect 'normal preset, standard program' ((Read-Config).preset -eq 'normal' -and (Read-Config).image -eq 'quality' -and (Get-Content "$(Split-Path $started.log)\control.txt") -match 'samples=1 bounces=6')
Expect 'told that it works, and to press F' ($out -match 'Path tracing is on' -and $out -match 'press F')
$global:got='';Start-Pack @('');Expect 'next time: one Enter and it starts, without checking the runtimes again' ($asked.Count -eq 1 -and $started -and !$global:got)
Start-Pack @('S');Expect 'S gives their settings back and starts' ((Read-Settings) -match 'global_illumination_quality = ultra' -and $started)
Start-Pack @('S');Expect 'S again: the path tracing ones' ((Read-Settings) -match 'global_illumination_quality = medium' -and $started)
Start-Pack 'C','4','2','4';Expect 'C: max, 1440p, DLAA' ((Read-Config).preset -eq 'max' -and (Read-Config).image -eq 'dlaa' -and (Read-Settings) -match '(?m)^upscaler_mode = native\s*$' -and (Read-Settings) -match '(?m)^upscaler_sharpening = off\s*$' -and (Get-FileHash "$Pack\vodka-0.9.2\vodka.exe").Hash -eq (Get-FileHash "$Pack\versions\vodka-pt-$tag-large.exe").Hash)
[IO.File]::WriteAllText($ini,(Read-Settings).Replace('upscaler_sharpening = off','upscaler_sharpening = 0.7'))
Start-Pack 'C','hello','1','1','';Expect 'a typing mistake is asked again; 1080p light; the chosen sharpness stays' ((Read-Config).preset -eq 'light' -and (Read-Config).resolution -eq '1920x1080' -and (Read-Config).image -eq 'quality' -and (Read-Settings) -match '(?m)^upscaler_sharpening = 0\.7\s*$')
Start-Pack 'C','2','2','2';Expect 'Balanced from the questions' ((Read-Config).image -eq 'balanced' -and (Read-Settings) -match '(?m)^upscaler_mode = balanced')
Start-Pack 'C','','3','';Expect '4K: performance is recommended, DLAA is not even offered' ((Read-Config).resolution -eq '3840x2160' -and $asked.Count -eq 4 -and $out -match '3\. DLSS Performance.*recommended' -and $out -notmatch '4\. DLAA' -and (Read-Settings) -match 'upscaler_mode = performance' -and (Is-Program ''))
Start-Pack 'C','','3','1';Expect '4K Quality: said to be heavy, with the large program' ($out -match '1\. DLSS Quality.*much heavier here' -and (Read-Config).image -eq 'quality' -and (Read-Settings) -match '(?m)^upscaler_mode = quality' -and (Is-Program '-large'))
Start-Pack @('');Expect 'and it stays at the next start' ((Read-Settings) -match '(?m)^upscaler_mode = quality' -and (Is-Program '-large'))
Start-Pack 'C','','3','2';Expect '4K Balanced: the large program too' ((Read-Settings) -match '(?m)^upscaler_mode = balanced' -and (Is-Program '-large'))
Start-Pack 'C','','3','';Expect 'back to 4K Performance: the standard one' ((Read-Settings) -match '(?m)^upscaler_mode = performance' -and (Is-Program ''))
Start-Sleep -Milliseconds 1100;Set-Content "$r\data\7952987A\saves\b.sav" 'farther'
Start-Pack '','';Expect 'newer save elsewhere: Enter keeps the pack''s' ($asked.Count -eq 2 -and !(Test-Path "$Pack\data\7952987A\saves\b.sav") -and $started)
Start-Pack '','N';Expect 'N takes it, the old one is put aside, settings stay' ((Test-Path "$Pack\data\7952987A\saves\b.sav") -and @(Get-ChildItem "$Pack\data" -Filter '7952987A-before-*').Count -eq 1 -and (Read-Settings) -match 'upscaler_sharpening = 0\.7')
$global:open=1;Start-Pack '','';Expect 'VODKA open: waits until it is closed' ($asked[-1] -match 'already open' -and $started)
$global:open=1;Start-Pack @() @{Install=$true};Expect 'VODKA open with -Install: refused' ($code -eq 1 -and $out -match 'already open')
Write-Host "`n######## the restart button of the F1 menu"
$old=Start-Process -FilePath "$env:SystemRoot\System32\cmd.exe" -WorkingDirectory $r -ArgumentList '/c' -RedirectStandardOutput "$r\a.txt" -RedirectStandardError "$r\b.txt" -PassThru
Start-Pack @() @{NoWait=$true;Preset='high';Image='performance';After=999999}
Expect 'game already gone: starts at once, no question' ($asked.Count -eq 0 -and $started -and (Read-Config).preset -eq 'high' -and (Read-Settings) -match '(?m)^upscaler_mode = performance')
Expect 'the menu knows its launcher' ($env:VODKA_PT_LAUNCHER -eq "$Pack\launch.ps1")
$global:closing=0
function global:Get-Process{param($Id,$Name,$ErrorAction) if($Id -eq 777 -and !$global:closing){$o=[pscustomobject]@{ProcessName='vodka'};return $o|Add-Member ScriptMethod WaitForExit {param($n) $global:closing++;$true} -PassThru}}
Start-Pack @() @{NoWait=$true;Preset='normal';Image='dlaa';Resolution='2560x1440';After=777}
Expect 'waits for the game to close, then starts the large program' ($global:closing -eq 1 -and $started -and (Get-FileHash "$Pack\vodka-0.9.2\vodka.exe").Hash -eq (Get-FileHash "$Pack\versions\vodka-pt-$tag-large.exe").Hash)
$global:closing=0;$global:stopped=0
function global:Get-Process{param($Id,$Name,$ErrorAction) if($Id -eq 777 -and !$global:stopped){$o=[pscustomobject]@{ProcessName='vodka'};return $o|Add-Member ScriptMethod WaitForExit {param($n) $global:stopped -gt 0} -PassThru}}
function global:Stop-Process{param($Id,[switch]$Force,$Confirm) $global:stopped=$Id}
Start-Pack @() @{NoWait=$true;Image='quality';After=777};Expect 'a game that hangs is stopped, that one only' ($global:stopped -eq 777 -and $started)
$global:stopped=0
function global:Get-Process{param($Id,$Name,$ErrorAction) if($Id -eq 777){[pscustomobject]@{ProcessName='notepad'}}}
Start-Pack @() @{NoWait=$true;Image='quality';After=777};Expect 'the number of another program: left alone' ($global:stopped -eq 0 -and $started)
Start-Pack @('') @{NoWait=$true;Image='dlaa';Resolution='3840x2160';After=999999};Expect 'an error stays on screen until Enter' ($code -eq 1 -and $asked[-1] -match 'Press Enter to close' -and !$started)
Start-Pack @() @{NoWait=$true;Image='quality';Resolution='3840x2160';After=999999};Expect 'Quality at 4K from the menu: the large program' ($started -and (Read-Settings) -match '(?m)^upscaler_mode = quality' -and (Is-Program '-large'))
Remove-Item function:\Stop-Process
function global:Get-Process{if($global:open -gt 0){$global:open--;'vodka'}}
$menu=Get-Content $repo\crates\larp-gpu\src\full_pt\menu.rs -Raw;$here=Get-Content "$Pack\launch.ps1" -Raw
$v=[regex]::Matches($menu,'"(samples=[^"]+)"')|ForEach-Object {$_.Groups[1].Value};Expect 'same four profiles as the menu' (@($v|Where-Object {$_ -match 'share='}).Count -ge 4 -and !@($v|Select-Object -First 4|Where-Object {!$here.Contains("'$_'")}).Count)
Write-Host "`n######## the settings chosen in the menus"
Clear-Pack;Start-Pack '','','','';Expect 'the menus know that these are the path tracing ones' ($env:VODKA_PT_SETTINGS -eq 'pathtracing')
[IO.File]::WriteAllText($ini,((Read-Settings) -replace 'upscaler_sharpening = 0\.3','upscaler_sharpening = 0.7'))
Start-Pack @() @{NoWait=$true;Preset='normal';Image='quality';Settings='mine';After=999999}
Expect 'your own: theirs, with path tracing, and the game starts' ($started -and (Read-Settings) -match 'global_illumination_quality = ultra' -and (Read-Settings) -match 'local_shadow_quality = ultra' -and (Read-Settings) -match '(?m)^frame_generation = off' -and $env:VODKA_PT_SETTINGS -eq 'mine' -and $env:VODKA_PT_FULL -eq '1' -and !$asked.Count)
[IO.File]::WriteAllText($ini,((Read-Settings) -replace 'crowd_density = 100%','crowd_density = 50%'))
Start-Pack @() @{NoWait=$true;Settings='mine';After=999999};Expect 'again: nothing is put back over what they changed' ((Read-Settings) -match 'crowd_density = 50%')
Start-Pack @() @{NoWait=$true;Settings='pathtracing';After=999999}
Expect 'optimised: as it was left' ($started -and (Read-Settings) -match 'reflection_quality = low' -and (Read-Settings) -match 'upscaler_sharpening = 0\.7' -and (Read-Settings) -match 'crowd_density = 100%' -and $env:VODKA_PT_SETTINGS -eq 'pathtracing')
Start-Pack @() @{NoWait=$true;Settings='mine';After=999999};Expect 'and their own, as they left them' ((Read-Settings) -match 'crowd_density = 50%' -and (Read-Settings) -match 'global_illumination_quality = ultra')
Start-Pack @() @{NoWait=$true;Image='dlaa';Resolution='2560x1440';Settings='pathtracing';After=999999};Expect 'optimised in DLAA: its own sharpness' ($started -and (Is-Program '-large') -and (Read-Settings) -match '(?m)^upscaler_mode = native')
Start-Pack @() @{PathTracingSettings=$true};Start-Pack @() @{MySettings=$true};Start-Pack @() @{PathTracingSettings=$true};Expect '-PathTracingSettings: the tested ones again, for this picture' ((Read-Settings) -match '(?m)^upscaler_sharpening = off' -and (Read-Settings) -match 'reflection_quality = low')
Write-Host "`n######## unzipped over version 29"
Clear-Pack;New-Item -ItemType Directory -Force "$Pack\data\7952987A\saves","$Pack\vodka-0.9.1","$Pack\settings-backup\x"|Out-Null
Set-Content "$Pack\data\7952987A\saves\mine.sav" 'progress';Set-Content "$Pack\vodka-0.9.1\bindings.ini" 'Sensitivity = 0.9';Set-Content "$Pack\vodka-0.9.1\bindings-copied.txt" 'x';Set-Content "$Pack\settings-backup\x\settings.ini" $theirs
$v29="[picture]`r`nupscaler = dlss`r`nupscaler_mode = quality`r`nupscaler_sharpening = 0.5`r`ntexture_sharpness = sharp`r`nmotion_blur = on`r`nglobal_illumination_quality = medium`r`n"
function Set-Before($image,$sharp){[IO.File]::WriteAllText($ini,$v29.Replace('= 0.5',"= $sharp"));@{game="$r\game\game_scarlett_master.exe";cache="$r\cache";save="$r\data";vodka="$r\VODKA 0.9.1";resolution='2560x1440';preset='normal';image=$image;sharpness=$image;settings='v29';settings_before="$Pack\settings-backup\x"}|ConvertTo-Json|Set-Content "$Pack\config.json" -Encoding UTF8}
New-Item -ItemType Directory -Force "$Pack\vodka-0.9.1\dlss"|Out-Null;Set-Content "$Pack\vodka-0.9.1\dlss\nvngx_dlssd.dll" 'from version 29'
Set-Before 'quality' '0.5';Start-Pack @('','')
Expect 'no download: version 29 has the last file' ((Get-Content "$Pack\vodka-0.9.2\dlss\nvngx_dlssd.dll") -eq 'from version 29')
Expect 'progress and key bindings stay' ((Test-Path "$Pack\data\7952987A\saves\mine.sav") -and (Get-Content "$Pack\vodka-0.9.2\bindings.ini" -Raw) -match '0\.9')
Expect 'what was changed since stays, only the sharpness is new' ((Read-Settings) -match 'motion_blur = on' -and (Read-Settings) -match '(?m)^upscaler_sharpening = 0\.3\s*$' -and (Read-Config).settings -eq '0.2.8' -and $started)
Set-Before 'quality' 'off';Start-Pack @('','');Expect 'a chosen sharpness stays' ((Read-Settings) -match '(?m)^upscaler_sharpening = off')
Expect 'what path tracing replaces goes to its lowest value' ((Read-Settings) -match '(?m)^reflection_quality = low\s*$' -and (Read-Settings) -match '(?m)^directional_shadow_quality = low\s*$' -and (Read-Settings) -match '(?m)^shadow_soft_shadows = low\s*$')
[IO.File]::WriteAllText($ini,((Read-Settings) -replace '(reflection_quality) = low','$1 = high'));Start-Pack @('');Expect 'once: what is chosen afterwards stays' ((Read-Settings) -match '(?m)^reflection_quality = high')
Set-Before 'quality' 'off';[IO.File]::AppendAllText($ini,"reflection_quality = high`r`ndirectional_shadow_quality = ultra`r`n");Start-Pack @('','');Expect 'the pack''s old value goes, a chosen one stays' ((Read-Settings) -match '(?m)^reflection_quality = low' -and (Read-Settings) -match '(?m)^directional_shadow_quality = ultra')
Set-Before 'quality' 'off';$c=Get-Content "$Pack\config.json" -Raw;Set-Content "$Pack\config.json" $c.Replace('2560x1440','3840x2160') -Encoding UTF8;Start-Pack @('','');Expect '4K from an older version: stays on performance' ((Read-Settings) -match '(?m)^upscaler_mode = performance' -and (Is-Program ''))
Set-Before 'dlaa' '0.2';Start-Pack @('','');Expect 'DLAA: from 0.2 to off' ((Read-Settings) -match '(?m)^upscaler_sharpening = off')
Start-Pack @() @{MySettings=$true};Expect 'the very first settings can still come back' ((Read-Settings) -match 'global_illumination_quality = ultra')
Write-Host "`n######## no launcher file: everything chosen by hand"
Clear-Pack;Move-Item $lc "$lc.off";$global:picks.Clear();foreach($p in "$r\game\game_scarlett_master.exe","$r\data\7952987A\saves","$r\cache\shaders"){$global:picks.Enqueue($p)}
$t0=Get-Date;$found=$true;Start-Pack 'N','F','F','','','',''
if($asked[0] -notmatch 'Use it'){$global:picks.Clear();foreach($p in "$r\game\game_scarlett_master.exe","$r\data\7952987A\saves","$r\cache\shaders"){$global:picks.Enqueue($p)};Clear-Pack;Start-Pack 'F','F','','','','';$found=$false}
Write-Host ("search on the drives: {0:n1} s, game found by itself: {1}" -f ((Get-Date)-$t0).TotalSeconds,$found)
Expect 'game, save and shaders chosen by hand' ($started -and (Read-Config).game -eq "$r\game\game_scarlett_master.exe" -and (Read-Config).save -eq "$r\data" -and (Read-Config).cache -eq "$r\cache" -and (Test-Path "$Pack\data\7952987A\saves\b.sav"))
Clear-Pack;$global:picks.Clear();$global:picks.Enqueue("$r\game\game_scarlett_master.exe")
Start-Pack @() @{Install=$true;Game="$r\game"};Expect 'no save, no shaders: a new game, and it says so' ($code -eq 0 -and $out -match 'a new game' -and $out -match 'very long' -and (Read-Settings) -match 'global_illumination_quality = medium')
Move-Item "$lc.off" $lc
Write-Host "`n######## refusals"
$sr=$env:SystemRoot;function global:Get-CimInstance{[pscustomobject]@{Name='AMD Radeon RX 7800 XT';CurrentHorizontalResolution=2560;CurrentVerticalResolution=1440}}
$env:SystemRoot="$r\none";Start-Pack @() @{Check=$true};$env:SystemRoot=$sr;Remove-Item function:\Get-CimInstance;Expect 'no RTX card: refused, clearly' ($code -eq 1 -and $out -match 'needs an NVIDIA RTX card')
Remove-Item function:\New-Object
$tmp=Join-Path $env:TEMP 'vodka-pt-launcher-test';New-Item -ItemType Directory -Force $tmp|Out-Null;Copy-Item -LiteralPath "$Pack\launch.ps1","$Pack\Play.cmd" $tmp
$o=(powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$tmp\launch.ps1" -Check|Out-String);Expect 'started from inside the zip: told to extract it' ($o -match 'Extract the whole zip')
Remove-Item "$tmp\launch.ps1";$o=(cmd /c "`"$tmp\Play.cmd`" < nul"|Out-String);Expect 'Play.cmd alone: told to extract the zip' ($o -match 'Extract the whole zip')
Remove-Item -Recurse -Force $tmp
Expect 'their settings still untouched at the end' ((Get-FileHash "$r\data\7952987A\settings.ini").Hash -eq $h0)
Clear-Pack;if(!$standIn){[IO.File]::WriteAllText($getter,$real)}
Remove-Item -Recurse -Force -LiteralPath $r
Write-Host "`n$ok OK, $bad failed"; exit $bad
