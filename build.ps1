$cargo = "$env:USERPROFILE\.cargo\bin"
$env:PATH = "$PSScriptRoot\tools\dlltool\target\release;$cargo;$env:PATH"
& "$cargo\cargo.exe" build --release --message-format short --manifest-path "$PSScriptRoot\tools\dlltool\Cargo.toml"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
& "$cargo\cargo.exe" build --release --message-format short --manifest-path "$PSScriptRoot\Cargo.toml"
exit $LASTEXITCODE
