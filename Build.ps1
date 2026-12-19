[CmdletBinding()]
param([switch]$Tests, [ValidateRange(1,8)][int]$Jobs = 1)
$ErrorActionPreference='Stop'
if(Get-Process -Name cargo,rustc,dxc,vodka,larp -ErrorAction SilentlyContinue){throw 'Build between game sessions.'}
$previousFlags=$env:CARGO_ENCODED_RUSTFLAGS
$remaps=foreach ($path in @($env:USERPROFILE,$PSScriptRoot)) {
    if ($path) {
        "--remap-path-prefix=$path=/build"
        "--remap-path-prefix=$($path.Replace('\','/'))=/build"
    }
}
$env:CARGO_ENCODED_RUSTFLAGS=($remaps + @('-C','target-feature=+crt-static')) -join [char]31
Push-Location $PSScriptRoot
try{
    Push-Location art
    try{
        # Rewriting an unchanged resource invalidates the Slint build and linker cache.
        $resource = Get-Item -LiteralPath 'fox.res' -ErrorAction SilentlyContinue
        $inputs = Get-Item -LiteralPath 'FoxR.rc','icon.ico'
        if (!$resource -or !$resource.Length -or ($inputs | Where-Object { $_.LastWriteTimeUtc -gt $resource.LastWriteTimeUtc })) {
            $rc=(Get-Command rc.exe -ErrorAction SilentlyContinue).Source
            if(!$rc){$rc=Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\rc.exe" |Sort-Object FullName -Descending|Select-Object -First 1 -ExpandProperty FullName}
            if(!$rc){throw 'Install the Windows SDK resource compiler.'}
            & $rc /nologo /fo fox.res FoxR.rc
            if($LASTEXITCODE){throw 'Icon or version resources failed'}
        }
    }finally{Pop-Location}
    if($Tests){
        & cargo.exe test --target x86_64-pc-windows-msvc --locked --release -j $Jobs -- --test-threads=1
    }else{
        & cargo.exe build --target x86_64-pc-windows-msvc --locked --release -j $Jobs
    }
    if($LASTEXITCODE){throw "Build or tests failed"}
}finally{Pop-Location;$env:CARGO_ENCODED_RUSTFLAGS=$previousFlags}
