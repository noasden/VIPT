# Brings the path tracing to a new version of VODKA:
#   pt\update.ps1 v0.9.3 -From <address of VODKA's repository>
# Takes that version from there, merges it into a branch of its own, compiles the shaders and checks the hooks.
# Installs and starts nothing. On a conflict it stops and says which files to settle.
param([Parameter(Mandatory)][string]$Version,[Parameter(Mandatory)][string]$From)
$ErrorActionPreference='Continue'
$repo=Split-Path $PSScriptRoot
$env:GIT_TERMINAL_PROMPT='0'; $env:GCM_INTERACTIVE='never'
function Stop-Here($why){ Write-Host "STOPPED: $why" -ForegroundColor Red; exit 1 }
Set-Location $repo
if(git status --porcelain --untracked-files=no){Stop-Here 'some changes are not committed (git status).'}
git fetch --quiet $From "refs/tags/${Version}:refs/tags/${Version}"
if($LASTEXITCODE){Stop-Here "version $Version was not found in $From."}
# This repository starts with one commit that holds all of VODKA 0.9.2. Git has to know where it stands in VODKA's history to merge.
if(!(git merge-base HEAD $Version)){
  git fetch --quiet $From 'refs/tags/v0.9.2:refs/tags/v0.9.2'
  $first=git rev-list --max-parents=0 HEAD
  if("$(git rev-parse "$first^{tree}")" -ne "$(git rev-parse 'v0.9.2^{tree}')"){Stop-Here 'the first commit is not VODKA 0.9.2.'}
  git replace --graft $first 'v0.9.2^{commit}'
}
$start=git branch --show-current
$branch="vodka-$($Version.TrimStart('v'))"
if($start -ne $branch){ git switch --quiet -c $branch; if($LASTEXITCODE){Stop-Here "the branch $branch already exists."} }
git merge --no-commit --no-ff $Version | Out-Null
# VODKA's automatic jobs, problem forms and donation button belong to its own repository, not to this one.
foreach($f in git ls-files --cached -- .github/workflows .github/FUNDING.yml .github/ISSUE_TEMPLATE | Where-Object {$_ -notmatch '/path-tracing'} | Sort-Object -Unique){ git rm --quiet --force -- $f }
$left=@(git diff --name-only --diff-filter=U)
if($left){
  Write-Host 'Files to settle by hand, then "git add" and "git commit":'
  $left | ForEach-Object {Write-Host "  $_"}
  Stop-Here "conflicts. To undo everything: git merge --abort; git switch $start"
}
git commit --quiet -m "Merge VODKA $Version"
if($LASTEXITCODE){Stop-Here 'git could not commit (are your name and email set?).'}
& "$PSScriptRoot\shaders.ps1"; if($LASTEXITCODE){Stop-Here 'a shader does not compile.'}
$python=(Get-Command python,py -ErrorAction SilentlyContinue | Where-Object {$_.Source -notmatch 'WindowsApps'} | Select-Object -First 1).Source
if(!$python){Stop-Here 'Python 3 was not found: run pt\check.py by hand.'}
& $python -I "$PSScriptRoot\check.py"; if($LASTEXITCODE){Stop-Here 'a hook is missing in this version (see above).'}
Write-Host "`nMerged and checked, on the branch $branch. Next: pt\build.ps1, then the version folder in pt\launcher\launch.ps1 and pt\package.ps1."
Write-Host 'After a first start, "python -I pt\check.py <game.err>" says whether the game still has all its passes.'
