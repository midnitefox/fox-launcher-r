[CmdletBinding()]
param([Parameter(Mandatory)][string]$Folder)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Folder).Path
$runtime = Join-Path $root 'Runtime'
$shaderDir = Join-Path $runtime 'shader-replace'
$repo = Split-Path $PSScriptRoot -Parent

# Run against a clean staging directory before starting the launcher.
function Assert-ReleaseFile([string]$Name, [string]$Digest = '') {
    $file = Get-Item -LiteralPath (Join-Path $root $Name)
    if ($file.PSIsContainer -or $file.Length -eq 0 -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Invalid file $Name"
    }
    if ($Digest -and (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash -ne $Digest) {
        throw "Unexpected digest for $Name"
    }
}
foreach ($name in @('Fox Launcher R.exe', 'VISE Controls.txt', 'LICENSE', 'NOTICES.md', 'THIRD-PARTY.txt', 'art/OFL.txt',
        'Runtime/fox-runtime.exe', 'Runtime/LICENSE', 'Runtime/licenses/Runtime-credits.md',
        'Runtime/licenses/Rust-dependencies.txt', 'Runtime/licenses/VISE.txt', 'Runtime/licenses/vicehook.txt',
        'Runtime/licenses/Luau.txt', 'Runtime/licenses/Dear-ImGui.txt', 'Runtime/licenses/D3D12MA-LICENSE.txt',
        'Runtime/licenses/D3D12MA-NOTICES.txt', 'Runtime/licenses/VI-Ultrawide-CREDITS.txt',
        'Runtime/licenses/Opus.txt', 'Runtime/licenses/libdeflate.txt')) {
    Assert-ReleaseFile $name
}
$files = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'components.json') | ConvertFrom-Json
foreach ($file in $files.PSObject.Properties) {
    Assert-ReleaseFile "Runtime/$($file.Name)" $file.Value
}
$manifest = Get-Content -LiteralPath (Join-Path $runtime 'vise-bundle.json') -Raw | ConvertFrom-Json
if ($manifest.bundled_plugins.Count -ne 1 -or $manifest.bundled_plugins[0] -ne 'plugins/vise-menu.asi') {
    throw 'Unexpected VISE plugin selection'
}
$catalog = Get-Content -LiteralPath (Join-Path $repo 'bridge/shipped_shaders.rs') -Raw
$released = ($catalog.Split('RELEASE_SHADERS')[-1] -split '\];')[0]
$expected = @([regex]::Matches($released, '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
$expected += 'nvidia-od/191ecaed66eea3b1.compute.dxil'
$actual = @(Get-ChildItem -LiteralPath $shaderDir -Recurse -File | ForEach-Object {
    $_.FullName.Substring($shaderDir.Length + 1).Replace('\','/')
})
if ($expected.Count -ne 183 -or (Compare-Object $expected $actual -CaseSensitive)) {
    throw 'The release shader set does not match the launcher inventory.'
}
foreach ($file in $expected) { Assert-ReleaseFile "Runtime/shader-replace/$file" }
$allowed = @('Fox Launcher R.exe', 'Runtime/fox-runtime.exe') +
    @($files.PSObject.Properties.Name | ForEach-Object { "Runtime/$_" })
$unexpected = Get-ChildItem -LiteralPath $root -Force -Recurse | Where-Object {
    $relative = $_.FullName.Substring($root.Length + 1).Replace('\','/')
    ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
    ($relative -match '^(data|Profiles|Game|cache|logs)(/|$)') -or
    ($relative -match '(^|/)(cover\.png|collection\.txt|\.disabled|\.git|\.env|fox-session\.lock)$') -or
    ($_.Extension -match '^\.(dll|exe|asi|json|ini|pdb|log|dmp|luau|rpf|cjs|ps1|cmd|bat)$' -and $relative -notin $allowed)
}
if ($unexpected) { throw 'Unexpected files or user data in staging. Start from an empty directory.' }
"Checked Fox Runtime, $($actual.Count) shader files and the stock VISE Menu installation."
