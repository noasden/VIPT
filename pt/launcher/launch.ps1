# Starts the game through VODKA 0.9.2 with path tracing, version 0.3.4.
# The easy way: double-click Play.cmd. It finds your VODKA by itself and asks for the rest.
#   -Check               : checks everything and shows what would be done. Writes and starts nothing
#   -Install             : prepares everything (settings backup, copy of your save, path tracing settings) without starting
#   -MySettings          : puts your own graphics settings back.   -PathTracingSettings : back to the path tracing ones
#   -Settings mine|pathtracing : starts with your own graphics settings, or with the path tracing ones as you left them (the menus use it)
#   -UseMySave           : takes the save of your normal VODKA again; the pack's one is put aside
#   -Preset light|normal|high|max   -Resolution 1920x1080|2560x1440|3840x2160...
#   -Image quality|balanced|performance|dlaa : DLSS in that mode, or DLAA (no upscaling, 1440p at most, much heavier).
#                          At 4K, quality and balanced trace as many pixels as 1440p DLAA or nearly: performance is the usual one there
#   -After <process id>  : waits for that game to close first (the F1 menu's restart button uses it)
#   -Game, -Cache, -Save, -Vodka : folders, remembered in config.json
# Never changes the game, your original VODKA, its settings or its save.
param(
    [ValidateSet('','light','normal','high','max')][string]$Preset='',
    [ValidateSet('','quality','balanced','performance','dlaa')][string]$Image='',
    [ValidateSet('','mine','pathtracing')][string]$Settings='',
    [string]$Resolution='',[string]$Game='',[string]$Cache='',[string]$Save='',[string]$Vodka='',
    [switch]$Check,[switch]$Install,[switch]$MySettings,[switch]$PathTracingSettings,[switch]$UseMySave,[switch]$NoWait,[int]$After=0
)
$ErrorActionPreference='Stop'
trap{
    Write-Host "`nSTOPPED: $($_.Exception.Message)" -ForegroundColor Red
    if($_.CategoryInfo.Category -ne 'OperationStopped'){Write-Host "(launch.ps1, line $($_.InvocationInfo.ScriptLineNumber))"}
    # Started by the game's own menu: this window would close before anyone has read it.
    if($After){$null=Read-Host "`nPress Enter to close"}
    exit 1
}
$here=$PSScriptRoot
$bin=Join-Path $here 'vodka-0.9.2'
$tag='0.3.4'
$look='0.2.8' # the version whose settings these are: they have not changed since
$title='7952987A' # the folder name VODKA gives to the game
$noLaunch=$Install -or $MySettings -or $PathTracingSettings
$quiet=$Check -or $noLaunch -or $NoWait
$utf8=New-Object Text.UTF8Encoding($false)
Write-Host "VODKA path tracing, version $tag`n" -ForegroundColor Cyan
if($env:TEMP -and (Test-Path -LiteralPath $env:TEMP) -and $here.StartsWith((Get-Item -LiteralPath $env:TEMP).FullName,[StringComparison]::OrdinalIgnoreCase)){throw 'This is running from a temporary folder. Extract the whole zip into a normal folder first (for example D:\VODKA-PathTracing), then double-click Play.cmd there.'}
foreach($f in "$here\versions\vodka-pt-$tag.exe","$here\versions\vodka-pt-$tag-large.exe","$bin\scripts\get-runtimes.ps1","$bin\shader-replace","$here\path-tracing-settings.ini"){if(!(Test-Path -LiteralPath $f)){throw "A file of the pack is missing: $f. Extract the whole zip again."}}

# ---- The graphics card
$cards=@()
try{$cards=@(& "$env:SystemRoot\System32\nvidia-smi.exe" '--query-gpu=name,driver_version,memory.total' '--format=csv,noheader,nounits' 2>$null|ForEach-Object{$x=$_ -split ',\s*';@{name=$x[0];driver=$x[1];gb=[math]::Round([int]$x[2]/1024)}})}catch{}
if(!$cards.Count){$cards=@(Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue|Where-Object {$_.Name -match 'NVIDIA'}|ForEach-Object {@{name=$_.Name;driver='';gb=0}})}
$card=@($cards|Where-Object {$_.name -match 'RTX'})[0]
if(!$card){throw "This needs an NVIDIA RTX card$(if($cards.Count){", and this PC has: $($cards[0].name)"}). It uses ray tracing and NVIDIA's Ray Reconstruction."}

# ---- Folders: config.json first, then what VODKA's own launcher already knows
$cfgPath=Join-Path $here 'config.json'
$played=Test-Path -LiteralPath $cfgPath;$read=$null
$cfg=[ordered]@{game='';cache='';save='';vodka='';resolution='';preset='';image='';sharpness='';settings='';settings_before='';settings_pack='';version=''}
if($played){
    $read=Get-Content -LiteralPath $cfgPath -Raw -Encoding UTF8|ConvertFrom-Json
    foreach($k in @($cfg.Keys)){if($read.$k){$cfg[$k]=[string]$read.$k}}
}
if($Game){$cfg.game=$Game};if($Cache){$cfg.cache=$Cache};if($Save){$cfg.save=$Save};if($Vodka){$cfg.vodka=$Vodka}
if($Resolution){$cfg.resolution=$Resolution};if($Image){$cfg.image=$Image};if($Preset){$cfg.preset=$Preset}
$known=@();$launchers=@()
foreach($root in @($env:LOCALAPPDATA,$env:APPDATA)|Where-Object {$_}){
    foreach($f in Get-ChildItem -LiteralPath $root -Filter 'launcher-config.json' -Recurse -Depth 3 -File -ErrorAction SilentlyContinue|Sort-Object LastWriteTime -Descending){
        try{$p=(Get-Content -LiteralPath $f.FullName -Raw -Encoding UTF8|ConvertFrom-Json).paths;if($p){$known+=$p;$launchers+=$f.FullName}}catch{}
    }
}
function First-Existing([string[]]$list){foreach($c in $list){if($c -and (Test-Path -LiteralPath $c)){return $c}};return ''}
function Ask([string]$question,[string]$default,[string[]]$allowed){
    while($true){
        $a="$(Read-Host $question)".Trim().ToUpperInvariant()
        if(!$a){return $default}
        if($a -in $allowed){return $a}
        Write-Host "  Please type one of: $($allowed -join ', '), or just press Enter."
    }
}
function Pick-Folder([string]$text){
    Add-Type -AssemblyName System.Windows.Forms
    $d=New-Object System.Windows.Forms.FolderBrowserDialog;$d.Description=$text;$d.ShowNewFolderButton=$false
    if($d.ShowDialog() -eq 'OK'){return $d.SelectedPath};return ''
}
$exeName='game_scarlett_master.exe'
$local=Join-Path $env:LOCALAPPDATA 'larp'
if(!$cfg.game){$cfg.game=First-Existing @($known|ForEach-Object{if($_.gameDir){Join-Path $_.gameDir $exeName}})}
if(!$cfg.cache){$cfg.cache=First-Existing (@($known|ForEach-Object{$_.cacheDir})+(Join-Path $local 'cache'))}
if(!$cfg.save){$cfg.save=First-Existing (@($known|ForEach-Object{$_.dataDir})+(Join-Path $local 'data'))}
if(!$cfg.vodka){$cfg.vodka=First-Existing @($known|ForEach-Object{if($_.larpExe){Split-Path $_.larpExe}})}
if($cfg.game -and (Test-Path -LiteralPath $cfg.game -PathType Container)){$cfg.game=Join-Path $cfg.game $exeName}
$gameThere={$cfg.game -and (Test-Path -LiteralPath $cfg.game -PathType Leaf)}
if(!(& $gameThere) -and !$quiet){
    Write-Host 'VODKA''s launcher does not say where the game is. Looking on your drives (a few seconds)...'
    $seen=@([IO.DriveInfo]::GetDrives()|Where-Object {$_.DriveType -eq 'Fixed' -and $_.IsReady}|ForEach-Object {Get-ChildItem -LiteralPath $_.RootDirectory.FullName -Filter $exeName -Recurse -Depth 2 -File -ErrorAction SilentlyContinue}|ForEach-Object FullName)
    if($seen.Count -and (Ask "Found: $($seen[0])  Use it? (Enter = yes, N = no)" 'Y' 'Y','N') -eq 'Y'){$cfg.game=$seen[0]}
    else{
        Write-Host "Choose $exeName in the window that opens (it is in your game's folder)."
        Add-Type -AssemblyName System.Windows.Forms
        $d=New-Object System.Windows.Forms.OpenFileDialog;$d.Title="Choose $exeName (your game's folder)";$d.Filter="Game|$exeName"
        if($d.ShowDialog() -eq 'OK'){$cfg.game=$d.FileName}
    }
}
if(!(& $gameThere)){throw "The game was not found. Start Play.cmd again and choose $exeName, or write its path in config.json (""game"")."}

$data=Join-Path $here 'data'
$copy=Join-Path $data $title
$ini=Join-Path $copy 'settings.ini'
$inPlace=Test-Path -LiteralPath $copy
if(!$quiet -and !$inPlace -and !($cfg.save -and (Test-Path -LiteralPath (Join-Path $cfg.save $title)))){
    Write-Host "`nNo VODKA save was found."
    if((Ask 'Enter = start a new game, F = choose the folder of my save' 'N' 'N','F') -eq 'F'){
        $s=Pick-Folder "Choose the folder that contains $title (VODKA's data folder)"
        if($s -match "\\$title(\\.*)?`$"){$s=$s.Substring(0,$s.LastIndexOf("\$title"))}
        if(!$s -or !(Test-Path -LiteralPath (Join-Path $s $title))){throw "There is no $title folder there. Start Play.cmd again."}
        $cfg.save=$s
    }
}
if($cfg.cache -and !(Test-Path -LiteralPath $cfg.cache -PathType Container)){throw "The cache folder in config.json does not exist: $($cfg.cache)"}
$hasShaders={$cfg.cache -and (Test-Path -LiteralPath (Join-Path $cfg.cache 'shaders'))}
if(!$quiet -and !(& $hasShaders)){
    Write-Host "`nThe shaders your VODKA already compiled were not found. Without them the first start is very long."
    if((Ask 'Enter = compile them again, F = choose VODKA''s cache folder' 'N' 'N','F') -eq 'F'){
        $s=Pick-Folder 'Choose the folder that contains "shaders" (VODKA''s cache folder)'
        if($s -match '\\shaders$'){$s=Split-Path $s}
        if(!$s -or !(Test-Path -LiteralPath (Join-Path $s 'shaders'))){throw 'There is no "shaders" folder there. Start Play.cmd again.'}
        $cfg.cache=$s
    }
}
$newCache=!(& $hasShaders)
if(!$cfg.cache){$cfg.cache=Join-Path $here 'cache'}

# ---- Choices: path tracing preset, resolution, image
# The same four as in the game's F1 menu.
$presets=[ordered]@{
    light=  @{text='Light  : fastest, a little more noise'; values='samples=1 bounces=3 picks=1 half=1 cells=32 reach=1200 sunreach=1200 restir=1 share=2'}
    normal= @{text='Normal : what was tested the most'; values='samples=1 bounces=6 picks=1 half=0 cells=48 reach=2000 sunreach=2000 restir=1 share=2'}
    high=   @{text='High   : twice the paths, farther away, slower'; values='samples=2 bounces=6 picks=2 half=0 cells=96 reach=2500 sunreach=2500 restir=1 share=2'}
    max=    @{text='Max    : four paths, eight bounces, slowest'; values='samples=4 bounces=8 picks=4 half=0 cells=128 reach=3500 sunreach=3500 restir=1 share=2'}
}
# The standard program holds at most 2.1 million pixels per frame before upscaling; the large one 5 million, for about 530 MB more video memory:
# DLAA, and DLSS Quality and Balanced at 4K.
# And VODKA only knows these sizes.
$sizesKnown='5120x2160 5120x1440 3840x2400 3840x2160 3840x1600 3840x1080 3440x1440 2880x1920 2880x1800 2560x1600 2560x1440 2560x1080 2160x1440 1920x1200 1920x1080 1680x1050 1664x936 1600x1200 1600x900 1440x1080 1440x900 1280x960 1280x800 1280x720' -split ' '
$part=[ordered]@{quality=0.4475;balanced=0.34;performance=0.25};$most=4980736
function Dlss-Mode([string]$size,[string]$kind){
    if($size -notin $sizesKnown -or $size -notmatch '^(\d{3,4})x(\d{3,4})$'){return ''}
    $n=[int]$Matches[1]*[int]$Matches[2]
    if($kind -eq 'dlaa'){if($n -le $most){return 'native'};return ''}
    # The one asked for, or the first lighter one that fits.
    foreach($k in @($part.Keys)[([array]::IndexOf(@($part.Keys),$kind))..2]){if($n*$part[$k] -le $most){return $k}}
    return ''
}
# Whether the standard program has room for this size in this mode.
function Fits-Standard([string]$size,[string]$mode){$w,$h=$size -split 'x';$mode -ne 'native' -and [int]$w*[int]$h*$part[$mode] -le 2097152}
# The sharpest mode that the standard program has room for: the one recommended.
function Usual-Image([string]$size){foreach($k in $part.Keys){if((Dlss-Mode $size $k) -eq $k -and (Fits-Standard $size $k)){return $k}};return 'performance'}
$v=@(Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue|Where-Object {$_.CurrentHorizontalResolution})|Sort-Object {[int]$_.CurrentHorizontalResolution*[int]$_.CurrentVerticalResolution}|Select-Object -Last 1
$screen=if($v){"$($v.CurrentHorizontalResolution)x$($v.CurrentVerticalResolution)"}else{''}
$bestSize=if((Dlss-Mode $screen 'quality') -and (Fits-Standard $screen 'performance')){$screen}else{'2560x1440'}
$settingsMine=$cfg.settings -eq 'mine'
# From one set of settings to the other: each is found again as it was left.
$swap=$Settings -and $settingsMine -ne ($Settings -eq 'mine')
if($swap){if($settingsMine){$PathTracingSettings=$true}else{$MySettings=$true}}
$older=$played -and !$read.version # than 0.3.3
# A picture only becomes the heavy kind when it is asked for: not because the screen is another one, nor because
# 'quality' and 'balanced' meant the sharpest that fits in the standard program before 0.3.3.
if($played -and !$Image -and $cfg.image -ne 'dlaa' -and $cfg.resolution -match '^\d+x\d+$' -and ($older -or $cfg.resolution -ne $read.resolution)){
    $m=Dlss-Mode $cfg.resolution $(if($cfg.image){$cfg.image}else{'quality'})
    if($m -and !(Fits-Standard $cfg.resolution $m)){$cfg.image=Usual-Image $cfg.resolution}
}
$ask=!$quiet -and !$Preset -and !$Image -and !$Resolution
if($ask -and $played -and $cfg.preset -and $cfg.resolution){
    $now="$($cfg.preset) preset, $($cfg.resolution), $(if($cfg.image -eq 'dlaa'){'DLAA'}else{"DLSS $(Dlss-Mode $cfg.resolution $cfg.image)"}), $(if($settingsMine){'your own'}else{'path tracing'}) graphics settings"
    Write-Host "Last time: $now"
    $a=Ask "Enter = play,  C = change these choices,  S = $(if($settingsMine){'put the path tracing graphics settings back'}else{'put my own graphics settings back'})" 'P' 'P','C','S'
    $ask=$a -eq 'C'
    if($a -eq 'S'){$swap=$true;if($settingsMine){$PathTracingSettings=$true}else{$MySettings=$true}}
}
if($ask){
    Write-Host "`nPath tracing preset:"
    $i=0;foreach($k in $presets.Keys){$i++;Write-Host "  $i. $($presets[$k].text)$(if($k -eq 'normal'){'   <- recommended'})"}
    $cfg.preset=@($presets.Keys)[[int](Ask 'Preset (1 to 4, Enter = 2)' '2' '1','2','3','4')-1]
    $sizes=@('1920x1080','2560x1440','3840x2160');if($bestSize -notin $sizes){$sizes+=$bestSize}
    Write-Host "`nResolution of your screen:"
    $i=0;foreach($k in $sizes){$i++;Write-Host "  $i. $k$(if($k -eq $bestSize -and $screen -eq $bestSize){'   <- your screen'})"}
    $d=[array]::IndexOf($sizes,$bestSize)+1
    $cfg.resolution=$sizes[[int](Ask "Resolution (1 to $($sizes.Count), Enter = $d)" "$d" @(1..$sizes.Count|ForEach-Object {"$_"}))-1]
    $usual=Usual-Image $cfg.resolution;$cfg.image=$usual
    # Only those that give something different on this screen.
    $kinds=@()
    foreach($k in @(@('quality','Quality    : sharpest'),@('balanced','Balanced   : more FPS'),@('performance','Performance: most FPS, softer'))){
        $m=Dlss-Mode $cfg.resolution $k[0]
        if($m -eq $k[0]){$kinds+=,@($k[0],"DLSS $($k[1])$(if(!(Fits-Standard $cfg.resolution $m)){', much heavier here, for cards with 12 GB or more'})")}
    }
    if(Dlss-Mode $cfg.resolution 'dlaa'){$kinds+=,@('dlaa','DLAA            : no upscaling, cleanest, far fewer FPS, for cards with 12 GB or more')}
    if($kinds.Count -eq 1){$cfg.image=$kinds[0][0]}
    if($kinds.Count -gt 1){
        Write-Host "`nPicture:"
        $i=0;$d=1;foreach($k in $kinds){$i++;if($k[0] -eq $usual){$d=$i};Write-Host "  $i. $($k[1])$(if($k[0] -eq $usual){'   <- recommended'})"}
        $cfg.image=$kinds[[int](Ask "Picture (1 to $($kinds.Count), Enter = $d)" "$d" @(1..$kinds.Count|ForEach-Object {"$_"}))-1][0]
    }
}
if(!$cfg.preset -or !$presets.Contains($cfg.preset)){$cfg.preset='normal'}
if(!$cfg.resolution){$cfg.resolution=$bestSize}
if($cfg.image -notin 'dlaa','quality','balanced','performance'){$cfg.image=Usual-Image $cfg.resolution}
if($cfg.resolution -notmatch '^\d{3,4}x\d{3,4}$'){throw "Unreadable resolution: $($cfg.resolution). Example: 2560x1440."}
$dlaa=$cfg.image -eq 'dlaa'
$dlssMode=Dlss-Mode $cfg.resolution $cfg.image
if($cfg.resolution -notin $sizesKnown){throw "VODKA does not know the resolution $($cfg.resolution). It knows: $($sizesKnown -join ', ')."}
if(!$dlssMode){throw "$(if($dlaa){'DLAA works up to 1440p (3440x1440 on ultrawide)'}else{'This version works up to 3840x2160'}), not $($cfg.resolution)."}
$choice=$presets[$cfg.preset]
$large=!(Fits-Standard $cfg.resolution $dlssMode)
$program=if($large){"vodka-pt-$tag-large.exe"}else{"vodka-pt-$tag.exe"}
$programPath=Join-Path $here "versions\$program"

# ---- Save and settings
$origin=if($cfg.save){Join-Path $cfg.save $title}else{''}
if($origin -and !(Test-Path -LiteralPath $origin)){$origin=''}
if($origin -and $inPlace -and (Resolve-Path -LiteralPath $origin).Path -eq (Resolve-Path -LiteralPath $copy).Path){throw '"save" in config.json is the pack''s own copy. Put the data folder of your normal VODKA there.'}
function Save-Date([string]$folder){
    if(!$folder -or !(Test-Path -LiteralPath "$folder\saves")){return $null}
    Get-ChildItem -LiteralPath "$folder\saves" -Recurse -File|Sort-Object LastWriteTime|Select-Object -Last 1 -ExpandProperty LastWriteTime
}
function Show-Date($d){$d.ToString('yyyy-MM-dd HH:mm',[Globalization.CultureInfo]::InvariantCulture)}
function Read-Ini([string]$path){if($path -and (Test-Path -LiteralPath $path)){[IO.File]::ReadAllText($path)}else{''}}
function Get-Value([string]$t,[string]$k){$m=[regex]::Matches($t,"(?m)^[ \t]*$k[ \t]*=[ \t]*([^\r\n;#]*)");if($m.Count){$m[$m.Count-1].Groups[1].Value.Trim()}else{$null}}
function Set-Value([string]$t,[string]$k,[string]$v){
    $m="(?m)^[ \t]*$k[ \t]*=[^\r\n]*"
    if($t -match $m){return [regex]::Replace($t,$m,"$k = $v")}
    if(!$t.Trim()){$t='[picture]'}
    return $t.TrimEnd()+"`r`n$k = $v`r`n"
}
$dCopy=Save-Date $copy;$dOrigin=Save-Date $origin
$newer=$inPlace -and $dOrigin -and (!$dCopy -or $dOrigin -gt $dCopy)
if($newer -and !$quiet -and !$UseMySave){
    Write-Host "`nYour normal VODKA has a newer save ($(Show-Date $dOrigin)) than this pack ($(if($dCopy){Show-Date $dCopy}else{'none'}))."
    if((Ask 'Enter = keep the pack''s save, N = take the newer one (the pack''s is put aside, not deleted)' 'K' 'K','N') -eq 'N'){$UseMySave=$true}
}
# path-tracing-settings.ini: [set] is always written, [reset] only if you had changed the value.
$set=[ordered]@{};$reset=[ordered]@{};$into=$null
foreach($line in Get-Content -LiteralPath "$here\path-tracing-settings.ini" -Encoding UTF8){
    $x=($line -replace '#.*$','').Trim()
    if($x -eq '[set]'){$into=$set}elseif($x -eq '[reset]'){$into=$reset}
    elseif($x -match '^(\w+)\s*=\s*(.+)$' -and $null -ne $into){$into[$Matches[1]]=$Matches[2].Trim()}
}
function Get-Changes([string]$t){
    $r=[ordered]@{}
    foreach($k in $set.Keys){if((Get-Value $t $k) -ne $set[$k]){$r[$k]=$set[$k]}}
    foreach($k in $reset.Keys){$v=Get-Value $t $k;if($null -ne $v -and $v -ne $reset[$k]){$r[$k]=$reset[$k]}}
    # F1, F2 and F3 belong to the path tracing.
    foreach($k in 'menu_key','panel_key'){if((Get-Value $t $k) -in 'f1','f2','f3'){$r[$k]='default'}}
    return $r
}
# 'v29': this folder comes from the version before this one. Its settings are the same but for the
# starting sharpness, which is seen to below: nothing else is written over what was changed since.
$ours='v29',$look
function Find-Backup([string]$folder){
    # The pack's folder may have been moved since.
    foreach($f in $folder,"$here\settings-backup\$(if($folder){Split-Path $folder -Leaf})"){if($folder -and (Test-Path -LiteralPath "$f\settings.ini")){return $f}}
    return ''
}
$left=if($swap -and $settingsMine){Find-Backup $cfg.settings_pack}else{''}
$write=!$MySettings -and !$left -and ($PathTracingSettings -or $cfg.settings -notin ($ours+'mine'))
$keepIni=$inPlace -and (Test-Path -LiteralPath $ini) -and $cfg.settings -in ($ours+'mine')
$source=if($inPlace -and (!$UseMySave -or $keepIni)){$ini}elseif($origin){"$origin\settings.ini"}else{''}
$plan=if($write){Get-Changes (Read-Ini $source)}else{[ordered]@{}}

# ---- Files of NVIDIA, Microsoft and SDL. They are not in this pack: their own licences apply, and VODKA has
# most of them already. What it does not have, VODKA's own script gets from its makers, and checks.
$runtimes=[ordered]@{
    'dlss\nvngx_dlss.dll'='DLSS','NVIDIA DLSS',57
    'dlss\nvngx_dlssd.dll'='DLSSRR','NVIDIA DLSS Ray Reconstruction',47
    'D3D12\D3D12Core.dll'='D3D12','Microsoft Direct3D 12',34
    'SDL3.dll'='SDL3','SDL3',1
}
$places=@("$here\vodka-0.9.1";$cfg.vodka)|Where-Object {$_ -and (Test-Path -LiteralPath $_)}
$verified=Join-Path $bin 'runtimes-verified.txt'
$toCopy=[ordered]@{};$toGet=@()
foreach($f in $runtimes.Keys){
    if(Test-Path -LiteralPath "$bin\$f"){continue}
    $from=First-Existing @($places|ForEach-Object {"$_\$f"})
    if($from){$toCopy[$f]=$from}else{$toGet+=,$runtimes[$f]}
}
$toGetText="$(@($toGet|ForEach-Object {$_[1]}) -join ', ') (about $((@($toGet|ForEach-Object {$_[2]})|Measure-Object -Sum).Sum) MB)"

function Warn([string]$t){Write-Host "              $t" -ForegroundColor Yellow}
Write-Host "`nCard        : $($card.name)$(if($card.gb){", $($card.gb) GB"})$(if($card.driver){", driver $($card.driver)"})"
$driver=0.0;if([double]::TryParse($card.driver,[Globalization.NumberStyles]::Float,[Globalization.CultureInfo]::InvariantCulture,[ref]$driver) -and $driver -lt 580){Warn 'Driver 580 or newer is recommended: older ones use an older denoiser.'}
if($large -and $card.gb -and $card.gb -lt 12){Warn "$(if($dlaa){'DLAA'}else{"DLSS $dlssMode at $($cfg.resolution)"}) is meant for 12 GB of video memory or more: expect very low FPS here."}
Write-Host "Game        : $($cfg.game)"
Write-Host "Shader cache: $($cfg.cache)";if($newCache){Warn 'No compiled shaders in there: the first start will be very long.'}
Write-Host "Your VODKA  : $(if($cfg.vodka){$cfg.vodka}else{'not found (only needed to copy your key bindings)'})"
if($inPlace -and !$UseMySave){
    Write-Host "Save        : the pack's own, $copy$(if($dCopy){" (last: $(Show-Date $dCopy))"})"
    if($newer){Warn "Your normal VODKA has a newer one ($(Show-Date $dOrigin)). -UseMySave takes it."}
}elseif($origin){Write-Host "Save        : a copy of $origin$(if($dOrigin){" (last: $(Show-Date $dOrigin))"})"}
else{Write-Host "Save        : a new game, in $copy" -ForegroundColor Yellow}
foreach($p in $known){
    if($p.dataDir -and $p.dataDir.TrimEnd('\') -ne $cfg.save.TrimEnd('\') -and ($d=Save-Date (Join-Path $p.dataDir $title))){Warn "Another save known to VODKA's launcher: $($p.dataDir) (last: $(Show-Date $d))"}
    if($p.cacheDir -and $p.cacheDir.TrimEnd('\') -ne $cfg.cache.TrimEnd('\') -and (Test-Path -LiteralPath (Join-Path $p.cacheDir 'shaders'))){Warn "Another cache known to VODKA's launcher: $($p.cacheDir)"}
}
Write-Host "Preset      : $($cfg.preset)  ($($choice.values))"
Write-Host "Resolution  : $($cfg.resolution), $(if($dlaa){'DLAA'}else{"DLSS $dlssMode"})  ($program)"
if($write){
    Write-Host "Settings    : $($plan.Count) to change. Yours are saved first, in settings-backup"
    $before=Read-Ini $source
    foreach($k in $plan.Keys){$v=Get-Value $before $k;Write-Host ("              {0,-34} {1} -> {2}" -f $k,$(if($null -eq $v){'(default)'}else{$v}),$plan[$k])}
}else{Write-Host "Settings    : $(if($MySettings){'yours are about to be put back'}elseif($left){'the path tracing ones are about to be put back, as you left them'}elseif($settingsMine){'yours (-PathTracingSettings goes back to the path tracing ones)'}else{'the path tracing ones, already in place'})"}
if($toCopy.Count){Write-Host "Runtimes    : $($toCopy.Count) to copy from your VODKA"}
if($toGet.Count){Write-Host "Runtimes    : to download from their makers: $toGetText"}
if($Check){Write-Host "`nCheck finished: nothing was written or started.";return}
if($After){
    # The game asked for this itself, after a second press on its restart button: it is closing.
    $old=Get-Process -Id $After -ErrorAction SilentlyContinue|Where-Object {$_.ProcessName -eq 'vodka'}
    if($old){
        Write-Host "`nWaiting for the game to close..."
        if(!$old.WaitForExit(45000)){Write-Host 'It does not close by itself: stopping it.';Stop-Process -Id $After -Force -Confirm:$false;$null=$old.WaitForExit(15000)}
        Start-Sleep -Seconds 2
    }
}
while(Get-Process -Name vodka,larp -ErrorAction SilentlyContinue){
    if($quiet){throw 'VODKA is already open: save your game and close it first.'}
    $null=Read-Host "`nVODKA is already open. Save your game, close it, then press Enter here"
}

# ---- Writing
$date=Get-Date -Format yyyyMMdd-HHmmss
try{[IO.File]::WriteAllText("$here\write-test.tmp",'');Remove-Item -LiteralPath "$here\write-test.tmp"}catch{throw "This folder cannot be written to: $here. Move the pack to a simple folder, for example D:\VODKA-PathTracing."}
if($toGet.Count -and !$quiet){
    if((Ask "`nMissing: $toGetText.`nEnter = download from NVIDIA, Microsoft and SDL (their own licences apply), N = stop" 'Y' 'Y','N') -eq 'N'){throw 'The game cannot start without them. VODKA''s own launcher can install them too: System, Runtimes.'}
}
foreach($f in $toCopy.Keys){
    New-Item -ItemType Directory -Force -Path (Split-Path "$bin\$f")|Out-Null
    Copy-Item -LiteralPath $toCopy[$f] -Destination "$bin\$f" -Force
}
if($toCopy.Count -or $toGet.Count -or !(Test-Path -LiteralPath $verified)){
    # It checks every file, whoever it comes from, and downloads what is missing or is another version.
    & "$bin\scripts\get-runtimes.ps1" -Destination $bin -Components @($runtimes.Values|ForEach-Object {$_[0]})
    Set-Content -LiteralPath $verified -Value $date -Encoding ASCII
}
if($MySettings){
    $mine=Find-Backup $cfg.settings_before
    if(!$mine){throw 'There is no backup of your settings: this pack never changed them.'}
}
if($UseMySave -and $inPlace){
    if(!$origin){throw 'The save of your normal VODKA was not found: nothing was changed.'}
    Move-Item -LiteralPath $copy -Destination "$copy-before-$date"
    Write-Host "The pack's previous save was put aside: $copy-before-$date"
}
# The save: a copy. The original is never written to.
if(!(Test-Path -LiteralPath $copy)){
    New-Item -ItemType Directory -Force -Path $data|Out-Null
    if($origin){Copy-Item -LiteralPath $origin -Destination $data -Recurse}
    else{New-Item -ItemType Directory -Force -Path $copy|Out-Null}
    # Settings already made in the pack stay, only the save changes.
    if($keepIni){Copy-Item -LiteralPath "$copy-before-$date\settings.ini" -Destination $ini -Force}
}
function Backup-Settings{
    # Never into a folder that exists: a backup does not replace another one.
    $n=1;$g=Join-Path $here "settings-backup\$date"
    while(Test-Path -LiteralPath $g){$n++;$g=Join-Path $here "settings-backup\$date-$n"}
    New-Item -ItemType Directory -Force -Path $g|Out-Null
    if(Test-Path -LiteralPath $ini){Copy-Item -LiteralPath $ini -Destination "$g\settings.ini"}else{[IO.File]::WriteAllText("$g\settings.ini",'',$utf8)}
    if($origin -and (Test-Path -LiteralPath "$origin\settings.ini")){Copy-Item -LiteralPath "$origin\settings.ini" -Destination "$g\your-vodka-settings.ini"}
    if($cfg.vodka -and (Test-Path -LiteralPath "$($cfg.vodka)\bindings.ini")){Copy-Item -LiteralPath "$($cfg.vodka)\bindings.ini" -Destination "$g\your-vodka-bindings.ini"}
    if($launchers.Count){Copy-Item -LiteralPath $launchers[0] -Destination "$g\launcher-config.json"}
    if((Test-Path -LiteralPath $ini) -and (Get-FileHash -LiteralPath "$g\settings.ini").Hash -ne (Get-FileHash -LiteralPath $ini).Hash){throw 'The backup of your settings failed: nothing was changed.'}
    Write-Host "Settings saved in: $g"
    return $g
}
if($MySettings){
    if($cfg.settings -ne 'mine'){$cfg.settings_pack=Backup-Settings}
    Copy-Item -LiteralPath "$mine\settings.ini" -Destination $ini -Force
    $cfg.settings='mine'
    Write-Host "Your own settings are back (from $mine)." -ForegroundColor Green
}elseif($left){
    $cfg.settings_before=Backup-Settings
    Copy-Item -LiteralPath "$left\settings.ini" -Destination $ini -Force
    $cfg.settings=$look
    Write-Host "The path tracing settings are back, as you left them (from $left)." -ForegroundColor Green
}elseif($write){
    $g=Backup-Settings
    $cfg.sharpness='' # to be set again below, for this picture
    # -MySettings must give yours back, not a copy already changed by the pack.
    if($cfg.settings -notin $ours){$cfg.settings_before=$g}
    $t=Read-Ini $ini
    foreach($k in $plan.Keys){$t=Set-Value $t $k $plan[$k]}
    [IO.File]::WriteAllText($ini,$t,$utf8)
    $cfg.settings=$look
    Write-Host 'The path tracing settings are in place.' -ForegroundColor Green
}
# Always: DLSS in the right mode, no frame generation (never tested with the path tracing).
$t=Read-Ini $ini
foreach($e in ([ordered]@{upscaler='dlss';upscaler_mode=$dlssMode;frame_generation='off'}).GetEnumerator()){$t=Set-Value $t $e.Key $e.Value}
# Starting sharpness: 0.3 with DLSS, none with DLAA, whose picture already has all its pixels (sharpening is what
# makes a path traced picture grainy). Same for the textures: "sharp" reads them one step finer than the picture,
# which hardens everything with DLAA; "soft" is exactly its size.
# Only once each time the kind of picture changes, and only over the value this launcher itself had set (0.5 and
# 0.2 in the version before): one chosen in the menu stays.
$kind=if($dlaa){'dlaa'}else{'dlss'}
if($cfg.settings -in $ours -and $cfg.sharpness -ne "$kind $look"){
    $to=if($dlaa){'off'}else{'0.3'}
    $last=switch($cfg.sharpness){'quality'{'0.5'}'dlaa'{'0.2'}"dlaa $look"{'off'}default{'0.3'}}
    if((Get-Value $t 'upscaler_sharpening') -in $null,'default',$last){$t=Set-Value $t 'upscaler_sharpening' $to}
    $from,$to=if($dlaa){'sharp','soft'}else{'soft','sharp'}
    if((Get-Value $t 'texture_sharpness') -in $null,'default',$from){$t=Set-Value $t 'texture_sharpness' $to}
    $cfg.sharpness="$kind $look"
}
# New in 0.3.3: two more settings that the path tracing replaces are on their lowest value. Once, and only over what
# the pack had left there.
if($older -and $cfg.settings -in $ours){
    if((Get-Value $t 'reflection_quality') -in $null,'default','high'){$t=Set-Value $t 'reflection_quality' 'low'}
    if((Get-Value $t 'directional_shadow_quality') -in $null,'default'){$t=Set-Value $t 'directional_shadow_quality' 'low'}
    if((Get-Value $t 'shadow_soft_shadows') -in $null,'default'){$t=Set-Value $t 'shadow_soft_shadows' 'low'}
}
if($cfg.settings -in $ours){$cfg.settings=$look}
[IO.File]::WriteAllText($ini,$t,$utf8)
# Your keyboard and mouse bindings, only once.
$mark=Join-Path $bin 'bindings-copied.txt'
if(!(Test-Path -LiteralPath $mark)){
    # Those of this pack's version before, unzipped in the same folder, come first.
    $bindings=First-Existing @("$here\vodka-0.9.1\bindings-copied.txt"|Where-Object {Test-Path -LiteralPath $_}|ForEach-Object {"$here\vodka-0.9.1\bindings.ini"})
    if(!$bindings -and $cfg.vodka){$bindings=First-Existing "$($cfg.vodka)\bindings.ini"}
    if($bindings){
        Copy-Item -LiteralPath $bindings -Destination "$bin\bindings.ini" -Force
        Set-Content -LiteralPath $mark -Value $date -Encoding ASCII
        Write-Host "Your key bindings were copied from $(Split-Path $bindings)."
    }
}
$cfg.version=$tag
$cfg|ConvertTo-Json|Set-Content -LiteralPath $cfgPath -Encoding UTF8
New-Item -ItemType Directory -Force -Path $cfg.cache|Out-Null
$exe=Join-Path $bin 'vodka.exe'
if(!(Test-Path -LiteralPath $exe) -or (Get-FileHash -LiteralPath $exe).Hash -ne (Get-FileHash -LiteralPath $programPath).Hash){Copy-Item -LiteralPath $programPath -Destination $exe -Force}
if($noLaunch){Write-Host "`nReady. To play: double-click Play.cmd.";return}

# ---- Start
$log=Join-Path $here "logs\$date-$($cfg.preset)"
New-Item -ItemType Directory -Force -Path $log|Out-Null
Set-Content -LiteralPath "$log\control.txt" -Value $choice.values -Encoding ASCII
Set-Content -LiteralPath "$here\logs\latest.txt" -Value $log -Encoding UTF8
Get-ChildItem Env:LARP_*,Env:VODKA_*|ForEach-Object{Remove-Item -LiteralPath "Env:$($_.Name)"}
$env:LARP_DATA_DIR=$data
$env:LARP_CACHE_DIR=$cfg.cache
$env:LARP_DLSS_PATH="$bin\dlss"
$env:LARP_RT='hardware'
$env:LARP_RESOLUTION=$cfg.resolution
$env:LARP_LAZY_PIPELINES='1'
$env:LARP_ONE_QUEUE='1'
$env:LARP_NO_MODS='1'
$env:LARP_HEAP_DIRECT='1'
$env:LARP_OBJECT_DIRECT='1'
# Sharpness is changed in the F10 menu: forcing it from here would lock it there.
$env:LARP_LOG='warn,larp_gpu::full_pt=info,larp_gpu::rt=info,larp_gpu::host=info,larp_gpu::dlss=info,larp_gpu::rr=info,larp_gpu::shader_replace=info'
$env:VODKA_PT_FULL='1'
$env:VODKA_PT_OUT=$log
# What the restart button of the F1 menu starts.
$env:VODKA_PT_LAUNCHER=$PSCommandPath
# Which settings this is, if there are two sets to choose from: the menus offer the other one.
$env:VODKA_PT_SETTINGS=if(Find-Backup $cfg.settings_before){if($cfg.settings -eq 'mine'){'mine'}else{'pathtracing'}}else{''}
$proc=Start-Process -FilePath $exe -WorkingDirectory $bin -ArgumentList @('run',"`"$($cfg.game)`"",'--console','series-x','--execute','--','-skipToIIS') -RedirectStandardOutput "$log\game.log" -RedirectStandardError "$log\game.err" -PassThru
$null=$proc.Handle
$proc.Id|Set-Content -LiteralPath "$log\pid.txt"
Write-Host "`nThe game is starting. Log: $log\game.err" -ForegroundColor Green
Write-Host 'If it waits on the title screen, press F on the keyboard.'
Write-Host 'In game: F1 = path tracing menu (state, FPS, presets, restart), F3 = on/off, F2 = split screen (original on the left).'
if($NoWait){return}
Write-Host 'Waiting for the first path traced frame (load your save)... You can close this window, the game keeps running.'
while(!$proc.WaitForExit(3000)){
    $t=Get-Content -LiteralPath "$log\game.err" -Tail 4000 -ErrorAction SilentlyContinue
    if($t -match 'pipeline refused|pipelines refused'){Write-Host "PROBLEM: the graphics card refused a step, so the path tracing is off. Update the NVIDIA driver, then try again. Log: $log\game.err" -ForegroundColor Red;break}
    if($t -match 'PT full: first frame'){Write-Host 'Path tracing is on. Have fun!' -ForegroundColor Green;break}
}
if($proc.HasExited){
    Write-Host "The game closed (code $($proc.ExitCode)). Last lines of the log:" -ForegroundColor Red
    $t=Get-Content -LiteralPath "$log\game.err" -Tail 400 -ErrorAction SilentlyContinue
    $t|Select-Object -Last 12
    if($t -match 'device removed|DEVICE_REMOVED|out of memory|OUTOFMEMORY'){Write-Host "`nThe card ran out of video memory or stopped answering: start again, press C, and take the Light preset, a lower resolution, or a lighter DLSS mode." -ForegroundColor Yellow}
    Write-Host 'If your normal VODKA does not start either, the problem is not this pack.'
}
