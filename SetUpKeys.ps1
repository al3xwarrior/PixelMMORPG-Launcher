# Makes the key that signs launcher and game updates. The public half goes into tauri.conf.json, the
# private half into the secrets of the two GitHub repos that build releases, and a copy into
# Documents for you to put somewhere safe.
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$launcher = "al3xwarrior/PixelMMORPG-Launcher"
$game = "al3xwarrior/PixelMMORPG"
$config = Join-Path $PSScriptRoot "src-tauri\tauri.conf.json"
$folder = Join-Path ([Environment]::GetFolderPath("MyDocuments")) "PixelMMORPG update key"
$key = Join-Path $folder "update.key"

function Stop-Here($text) { Write-Host $text -ForegroundColor Red; exit 1 }
foreach ($tool in "gh", "npx") { if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { Stop-Here "$tool isn't installed." } }
if (-not (Test-Path "node_modules")) { npm.cmd install --no-fund --no-audit; if ($LASTEXITCODE) { Stop-Here "npm install failed." } }
foreach ($repo in $launcher, $game) {
	gh repo view $repo --json name | Out-Null
	if ($LASTEXITCODE) { Stop-Here "Can't see $repo on GitHub. Make it first, and log in with: gh auth login" }
}

$text = [IO.File]::ReadAllText($config)
$known = [regex]::Match($text, '"pubkey": "([^"]*)"').Groups[1].Value
if (Test-Path $key) {
	# Run again: give GitHub the same key. A new one would lock out every launcher that is out there.
	Write-Host "Using the key that is already in $folder"
	$password = [IO.File]::ReadAllText((Join-Path $folder "password.txt")).Trim()
} elseif ($known) {
	Stop-Here "tauri.conf.json has a public key, but its private half isn't in $folder. Put your backup there first."
} else {
	New-Item -ItemType Directory -Force $folder | Out-Null
	$bytes = New-Object byte[] 24
	[Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
	$password = -join ($bytes | ForEach-Object { $_.ToString("x2") })
	[IO.File]::WriteAllText((Join-Path $folder "password.txt"), $password)
	npx.cmd tauri signer generate -w $key -p $password --ci | Out-Null
	if ($LASTEXITCODE -or -not (Test-Path $key)) { Stop-Here "Couldn't make the key." }
}

$public = [IO.File]::ReadAllText("$key.pub").Trim()
if ($known -and $known -ne $public) { Stop-Here "The key in $folder doesn't belong to the one in tauri.conf.json." }
[IO.File]::WriteAllText($config, $text.Replace("`"pubkey`": `"$known`"", "`"pubkey`": `"$public`""))

$private = [IO.File]::ReadAllText($key).Trim()
foreach ($repo in $launcher, $game) {
	gh secret set TAURI_SIGNING_PRIVATE_KEY --repo $repo --body $private
	if ($LASTEXITCODE) { Stop-Here "Couldn't save the key in $repo." }
	gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo $repo --body $password
	if ($LASTEXITCODE) { Stop-Here "Couldn't save the password in $repo." }
}
Write-Host ""
Write-Host "Done. Two things left:" -ForegroundColor Green
Write-Host "1. Copy the folder '$folder' somewhere safe that isn't this PC, such as a password manager."
Write-Host "   Without it you can never update launchers that people already have."
Write-Host "2. Commit and push the change in src-tauri\tauri.conf.json."
