# Makes the zip that players download:   pt\package.ps1   ->   dist\VODKA-PathTracing-<version>.zip and SHA256SUMS.txt
#   -SkipBuild   takes the programs already built with "pt\build.ps1 -Release" and "pt\build.ps1 -Release -Big"
#   -Standard, -Large   those two programs, if they are somewhere else
# In the zip: our two programs, the launcher, VODKA's replaced shaders, the licences and the full source code.
# Not in the zip: the game, and the files of NVIDIA, Microsoft and SDL (the launcher gets those from their makers).
param([switch]$SkipBuild,[string]$Standard='',[string]$Large='')
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot; $vodka='vodka-0.9.2'; $name='VODKA-PathTracing'
function Find-One([string]$file,[string]$pattern){
    $m=[regex]::Match([IO.File]::ReadAllText("$repo\$file"),$pattern); if(!$m.Success){throw "Not found in ${file}: $pattern"}; $m.Groups[1].Value
}
Push-Location $repo
try{
    # One version, said in four places.
    $version=Find-One 'pt\launcher\launch.ps1' "(?m)^\`$tag='([^']+)'"
    foreach($o in (Find-One 'crates\larp-hle\src\settings\menu\pathtracing.rs' 'const VERSION: &str = "([^"]+)"'),(Find-One 'pt\CHANGELOG.md' '(?m)^## (\S+)'),(Find-One 'pt\launcher\README.txt' '(?m)^VODKA PATH TRACING (\d[\d.]*\d)')){
        if($o -ne $version){throw "The launcher says version $version, another file says $o."}
    }
    if("vodka-$(Find-One 'apps\larp\Cargo.toml' '(?m)^version = "([^"]+)"')" -ne $vodka){throw "This repository is no longer $vodka`: change it here and in the launcher."}
    if(git status --porcelain){throw 'Commit your changes first: the zip holds the source code of the last commit.'}
    if(!$SkipBuild){
        & "$PSScriptRoot\build.ps1" -Release -Big; if($LASTEXITCODE){throw 'The large program does not compile.'}
        & "$PSScriptRoot\build.ps1" -Release; if($LASTEXITCODE){throw 'The standard program does not compile.'}
    }
    if(!$Standard){$Standard="$repo\target\pt\release\vodka.exe"}
    if(!$Large){$Large="$repo\target\pt-big\release\vodka.exe"}

    $dist="$repo\dist"; $top="$dist\$name"
    if(Test-Path -LiteralPath $top){Remove-Item -LiteralPath $top -Recurse -Force}
    foreach($d in 'versions','source',"$vodka\scripts","$vodka\licenses","$vodka\shader-replace"){$null=New-Item -ItemType Directory -Force "$top\$d"}
    Copy-Item -LiteralPath $Standard "$top\versions\vodka-pt-$version.exe"
    Copy-Item -LiteralPath $Large "$top\versions\vodka-pt-$version-large.exe"
    if((Get-FileHash $Standard).Hash -eq (Get-FileHash $Large).Hash){throw 'The two programs are the same.'}
    # Texts for Windows: its Notepad and cmd.exe want both characters at the end of a line.
    foreach($f in Get-ChildItem "$PSScriptRoot\launcher" -File){
        [IO.File]::WriteAllText("$top\$($f.Name)",([IO.File]::ReadAllText($f.FullName) -replace "`r?`n","`r`n"),(New-Object Text.UTF8Encoding($false)))
    }
    $copies=[ordered]@{
        'LICENSE'='LICENSE'; 'scripts\get-runtimes.ps1'='scripts\get-runtimes.ps1'
        'licenses\Archivo-OFL.txt'='crates\larp-overlay\assets\OFL.txt'
        'licenses\D3D12MA-LICENSE.txt'='crates\larp-gpu\d3d12ma\LICENSE.txt'; 'licenses\D3D12MA-NOTICES.txt'='crates\larp-gpu\d3d12ma\NOTICES.txt'
        'licenses\NIS-LICENSE.txt'='crates\larp-gpu\src\nis\LICENSE.txt'; 'licenses\VI-Ultrawide-CREDITS.txt'='crates\larp-ultrawide\CREDITS.txt'
    }
    foreach($k in $copies.Keys){Copy-Item -LiteralPath "$repo\$($copies[$k])" "$top\$vodka\$k"}
    # VODKA's replaced shaders, as compiled by the build: those of its own release, by its own fingerprint of them.
    $retired=[regex]::Matches((Find-One 'crates\larp-gpu\src\retired_shaders.rs' '(?ms)const RETIRED:\s*&\[&str\]\s*=\s*&\[(.*?)\];'),'"([^"]+)"')|ForEach-Object {$_.Groups[1].Value}
    $files=[string[]]@(Get-ChildItem "$repo\shaders\replace" -File|Where-Object {$_.Extension -in '.hlsl','.views','.interface','.cbvs','.srvs','.tsrvs','.tuavs' -and $_.BaseName -notin $retired}|ForEach-Object {$_.Name -replace '\.hlsl$','.dxil'})
    $files+='nvidia-od/191ecaed66eea3b1.compute.dxil'
    $null=New-Item -ItemType Directory -Force "$top\$vodka\shader-replace\nvidia-od"
    [Array]::Sort($files,[StringComparer]::Ordinal)
    $all=[Security.Cryptography.SHA256]::Create(); $one=[Security.Cryptography.SHA256]::Create(); $line=New-Object IO.MemoryStream
    foreach($f in $files){
        $b=[IO.File]::ReadAllBytes("$repo\target\shader-replace\$f"); [IO.File]::WriteAllBytes("$top\$vodka\shader-replace\$f",$b)
        $n=[Text.Encoding]::UTF8.GetBytes($f)+[byte[]]@(0)+$one.ComputeHash($b); $line.Write($n,0,$n.Length)
    }
    $hash=[BitConverter]::ToString($all.ComputeHash($line.ToArray())).Replace('-','').ToLowerInvariant()
    if($hash -ne (Find-One 'launcher\src-tauri\src\pcsetup.rs' 'const SHADER_PACK_SHA256:\s*&str\s*=\s*"([0-9a-f]{64})"')){throw "The replaced shaders are not those of this version of VODKA ($hash)."}
    # The GPL asks for it: whoever gets the zip gets the source code too.
    git archive --format=zip "--prefix=$name-$version-source/" -o "$top\source\$name-$version-source.zip" HEAD
    if($LASTEXITCODE){throw 'git archive failed.'}
    # No name of this PC in it. VODKA itself keeps the folder it was compiled in: compile in one that does not hold your name.
    $private=@($env:USERNAME,$env:COMPUTERNAME)|Where-Object {$_ -and $_.Length -gt 3}
    foreach($f in Get-ChildItem $top -Recurse -File){
        $t=[Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($f.FullName))
        foreach($p in $private){
            foreach($w in $p,($p -replace '\\','/'),[Text.Encoding]::GetEncoding(28591).GetString([Text.Encoding]::Unicode.GetBytes($p))){
                if($t.IndexOf($w,[StringComparison]::OrdinalIgnoreCase) -ge 0){throw "$($f.Name) contains '$p', a name of this PC."}
            }
        }
    }
    Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem
    $zip="$dist\$name-$version.zip"; if(Test-Path -LiteralPath $zip){Remove-Item -LiteralPath $zip}
    $a=[IO.Compression.ZipFile]::Open($zip,'Create')
    try{
        foreach($f in Get-ChildItem $top -Recurse -File){$null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($a,$f.FullName,$f.FullName.Substring($dist.Length+1).Replace('\','/'),'Optimal')}
    }finally{$a.Dispose()}
    $sum=(Get-FileHash $zip).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$dist\SHA256SUMS.txt","$sum  $(Split-Path $zip -Leaf)`n")
    Write-Host ("Ready: {0} ({1:n1} MB)`nSHA-256: {2}" -f $zip,((Get-Item $zip).Length/1MB),$sum)
}finally{Pop-Location}
