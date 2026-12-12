# Build the Windows installer of Hana Editor and publish it to the download site (the same site as Hana Harness, Base, Lens and Monitor).
#   scripts\release.ps1 -Version 0.1.0            build + selftest + upload
#   scripts\release.ps1 -Version 0.1.0 -DryRun    build + selftest, upload nothing, needs no signing key (unsigned installer)
#
# Needs: Rust (stable, MSVC), Node 22, ssh/scp. Tauri downloads NSIS itself on the first build.
# Environment (all optional): HANA_SITE_URL, HANA_SITE_HOST (default deploy@119.10.138.115), HANA_SITE_KEY
# (default ~/.ssh/ai-companion-core-github-actions), HANA_SITE_DIR (default /home/deploy/hana-harness/site), HANA_RELEASE_BRANCH.
#
# The installer is signed with the shared updater key (Credential Manager; a dry run is unsigned and needs no key); editor/latest-windows-x86_64.json and editor/latest.json
# are written for the in-app updater. Same layout and rules as Hana Base: editor/builds.json + editor/files/<version>/HanaEditor-<version>-setup.exe.
# Windows only for now (no Mac build yet); the feeds are merged with scripts/release-lib.mjs (node), so a later Mac build
# can join without dropping Windows.
# The change log is written by hand in release-notes\NEXT.md (plain sentences, never raw PR titles) and needs a line
# "approved: YYYY-MM-DD" that is added only after the owner said OK. Without it nothing is uploaded.
# Language-helper mirror: every pinned helper archive (jdtls, Temurin JRE, Node, 35 npm packages) must also sit on the site as
# editor/helpers-<file> (flat, one folder deep), because the company network may block GitHub but not our site. The step asks the
# built app for its list (hana-editor.exe --helpers-manifest), checks each name with a HEAD request, and for a missing one downloads
# the original, checks the pinned hash, and uploads it. A dry run only lists what it would upload (nothing is downloaded or sent).
# Uploading changes the shared VPS: only run without -DryRun after the owner said yes.
param(
  [Parameter(Mandatory = $true)][string]$Version,
  [switch]$DryRun,
  [switch]$HelpersAllPlatforms   # also mirror the Linux and Mac helper archives (default: Windows + platform-independent ones)
)
# Cmdlets stop on error; native programs are judged by their exit code (they write progress to stderr).
$ErrorActionPreference = 'Continue'
$PSDefaultParameterValues['*:ErrorAction'] = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$OutputEncoding = [Text.UTF8Encoding]::new($false)
$Root = Resolve-Path (Join-Path $PSScriptRoot '..')
Set-Location $Root
$Url = if ($env:HANA_SITE_URL) { $env:HANA_SITE_URL } else { 'https://hana-harness.cortexboxai.com' }
$SiteHost = if ($env:HANA_SITE_HOST) { $env:HANA_SITE_HOST } else { 'deploy@119.10.138.115' }
$Key = if ($env:HANA_SITE_KEY) { $env:HANA_SITE_KEY } else { Join-Path $HOME '.ssh/ai-companion-core-github-actions' }
$SiteDir = if ($env:HANA_SITE_DIR) { $env:HANA_SITE_DIR } else { '/home/deploy/hana-harness/site' }
$Platform = 'windows-x86_64'
$SshOpts = @('-i', $Key, '-o', 'BatchMode=yes', '-o', 'IdentitiesOnly=yes')
$Utf8 = [Text.UTF8Encoding]::new($false)

function Say($m) { Write-Host "* $m" }
function Die($m) { Write-Host "ERROR: $m" -ForegroundColor Red; exit 1 }
function Remote([string]$cmd) { $o = ssh @SshOpts $SiteHost $cmd; if ($LASTEXITCODE -ne 0) { Die "ssh failed: $cmd" }; $o }
function RemotePut([string]$local, [string]$rel) {  # atomic: upload to .tmp, then mv
  $dir = ($rel -replace '/[^/]*$', '')
  if ($dir -ne $rel) { Remote "mkdir -p '$SiteDir/$dir'" | Out-Null }
  scp @SshOpts -q $local "${SiteHost}:$SiteDir/$rel.tmp"; if ($LASTEXITCODE -ne 0) { Die "upload of $rel failed" }
  Remote "chmod 644 '$SiteDir/$rel.tmp' && mv '$SiteDir/$rel.tmp' '$SiteDir/$rel'" | Out-Null
}
function RemoteGet([string]$rel, [string]$local) {  # remote file -> local file (empty when missing)
  $t = (Remote "cat '$SiteDir/$rel' 2>/dev/null || true") -join "`n"
  [IO.File]::WriteAllText($local, $t, $Utf8)
}
$Lib = Join-Path $Root 'scripts/release-lib.mjs'


# The signing key of the in-app updater lives in Windows Credential Manager (made by scripts\new-update-key.ps1 in hana-monitor):
# hana-apps-updater/private-key and hana-apps-updater/password. Nothing is written to disk or printed.
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class HanaAppsCred {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  struct CREDENTIAL { public uint Flags; public uint Type; public string TargetName; public string Comment; public long LastWritten; public uint BlobSize; public IntPtr Blob; public uint Persist; public uint AttrCount; public IntPtr Attrs; public string Alias; public string User; }
  [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CredRead(string target, uint type, uint flags, out IntPtr cred);
  [DllImport("advapi32.dll")] static extern void CredFree(IntPtr cred);
  public static string Read(string target) {
    IntPtr p; if (!CredRead(target, 1, 0, out p)) return null;
    try {
      var c = (CREDENTIAL)Marshal.PtrToStructure(p, typeof(CREDENTIAL));
      var b = new byte[c.BlobSize]; Marshal.Copy(c.Blob, b, 0, b.Length);
      bool u16 = b.Length > 1 && b.Length % 2 == 0 && b[1] == 0;
      return (u16 ? Encoding.Unicode.GetString(b) : Encoding.UTF8.GetString(b)).Trim('\0');
    } finally { CredFree(p); }
  }
}
'@

# 1. checks that need no network
if ($Version -notmatch '^\d+\.\d+\.\d+$') { Die "Version must look like 0.1.0, got '$Version'." }
if (git status --porcelain) { Die 'The working tree is not clean. Commit or stash first.' }
$Want = if ($env:HANA_RELEASE_BRANCH) { $env:HANA_RELEASE_BRANCH } else { 'release/v0.1.0' }
$Branch = (git rev-parse --abbrev-ref HEAD).Trim()
if ($Branch -ne $Want) { Die "Releases are built from $Want, but this is '$Branch'. Merge first (or set HANA_RELEASE_BRANCH)." }
$Commit = (git rev-parse HEAD).Trim()
$CommitTime = (git show -s --format=%cI HEAD).Trim()
Say "version $Version from $($Commit.Substring(0,7)) ($Platform)"

# the version lives in three files and all three must say the same thing (the app text reads Cargo.toml)
$V = (& node $Lib versions) -join "`n" | ConvertFrom-Json
if ($V.cargo -ne $Version -or $V.tauri -ne $Version -or $V.ui -ne $Version) { Die "Cargo.toml says $($V.cargo), src-tauri/tauri.conf.json says $($V.tauri), ui/package.json says $($V.ui); all three must say $Version." }

# 2. change log: must be approved before the long build
$NotesFile = Join-Path $Root 'release-notes/NEXT.md'
if (-not (Test-Path $NotesFile)) { Die 'release-notes/NEXT.md is missing: write the change log and get it approved first.' }
# rules in scripts/release-lib.mjs (approved line, bullet lines, no PR numbers); it prints the notes as a JSON array
$notesArgs = @($Lib, 'notes', $NotesFile); if ($DryRun) { $notesArgs += '--dry-run' }
$NotesJson = (& node @notesArgs) -join "`n"
if ($LASTEXITCODE -ne 0) { Die 'the change log is not ready (see the line above); nothing was built.' }
$Notes = @(ConvertFrom-Json $NotesJson | ForEach-Object { $_ })  # Windows PowerShell 5 gives a JSON array as one object: unroll it

# 3. never publish a version twice for Windows, nor one older than what is out (a version the Mac already published is fine)
$Work = Join-Path $env:TEMP "hana-editor-release-$([guid]::NewGuid().ToString('N'))"; New-Item -ItemType Directory $Work | Out-Null
if (-not $DryRun) {
  RemoteGet 'editor/builds.json' (Join-Path $Work 'builds.json')
  & node $Lib check (Join-Path $Work 'builds.json') $Version $Platform
  if ($LASTEXITCODE -ne 0) { Die 'the version check refused this build (see the line above).' }
}

# 4. checks, then the installer (per-user NSIS, no admin rights)
$log = Join-Path $env:TEMP 'hana-editor-release-build.log'
Say 'core tests...'
cargo test -p editor-core *> $log
if ($LASTEXITCODE -ne 0) { Get-Content $log -Tail 30; Die "core tests failed (full log: $log)." }
Push-Location (Join-Path $Root 'ui'); npm ci *>> $log; $c1 = $LASTEXITCODE; npm test *>> $log; $c2 = $LASTEXITCODE; Pop-Location
if ($c1 -ne 0 -or $c2 -ne 0) { Get-Content $log -Tail 30; Die "UI install or tests failed (full log: $log)." }
# a dry run needs no key: it builds an unsigned installer (no updater files) just to prove the build and the selftest
if (-not $DryRun) {
  $env:TAURI_SIGNING_PRIVATE_KEY = [HanaAppsCred]::Read('hana-apps-updater/private-key')
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [HanaAppsCred]::Read('hana-apps-updater/password')
  if (-not $env:TAURI_SIGNING_PRIVATE_KEY -or -not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) { Die 'The updater signing key is not in Credential Manager (hana-apps-updater/private-key and /password). See hana-monitor docs\update-key.md.' }
}
# Report a problem: the anti-noise key of this app (line "editor=<key>" in the owner's file, never in git, never printed) is compiled into the Rust side.
$keysFile = if ($env:HANA_REPORT_KEYS_FILE) { $env:HANA_REPORT_KEYS_FILE } else { Join-Path $HOME 'hana-report-keys.txt' }
$env:HANA_REPORT_KEY = ''
if (Test-Path $keysFile) { foreach ($l in Get-Content $keysFile) { if ($l -match '^\s*(?:HANA_REPORT_KEY_)?editor\s*=\s*(\S+)\s*$') { $env:HANA_REPORT_KEY = $Matches[1] } } }
if (-not $env:HANA_REPORT_KEY) { Say 'WARNING: no report key for editor in hana-report-keys.txt: Report a problem is OFF in this build.' } else { Say 'report key found (not shown): Report a problem is on.' }
Say 'tauri build (signed for the in-app updater)...'
# Windows PowerShell 5 strips the quotes of a JSON argument, so the version override goes in a file; run from the repo root so the CLI finds src-tauri.
$conf = Join-Path $Work 'tauri-version.json'
$confJson = if ($DryRun) { '{"version":"' + $Version + '","bundle":{"createUpdaterArtifacts":false}}' } else { '{"version":"' + $Version + '"}' }
[IO.File]::WriteAllText($conf, $confJson, $Utf8)
& (Join-Path $Root 'ui/node_modules/.bin/tauri.cmd') build --config $conf --bundles nsis *>> $log; $code = $LASTEXITCODE
Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
if ($code -ne 0) { Get-Content $log -Tail 30; Die "tauri build failed (full log: $log)." }
$Built = Get-ChildItem (Join-Path $Root 'target/release/bundle/nsis') -Filter "*$Version*setup.exe" | Select-Object -First 1
if (-not $Built) { Die 'installer not found under target\release\bundle\nsis.' }
$Signature = ''
if (-not $DryRun) {
  $SigFile = "$($Built.FullName).sig"
  if (-not (Test-Path $SigFile)) { Die "signature file not found next to the installer ($SigFile): is bundle.createUpdaterArtifacts on?" }
  $Signature = [IO.File]::ReadAllText($SigFile, $Utf8).Trim()
}

# 5. selftest: headless, no window on the screen, data in a temp folder
$env:APPDATA = Join-Path $Work 'appdata'
$st = & (Join-Path $Root 'target/release/hana-editor.exe') --selftest | Out-String
$stCode = $LASTEXITCODE
if ($stCode -ne 0 -or ($st | ConvertFrom-Json).ok -ne $true) { Die "selftest failed (exit $stCode): $st" }
$stVersion = ($st | ConvertFrom-Json).version
if ($stVersion -ne $Version) { Die "The app says it is version $stVersion but you are releasing $Version. Set the version in Cargo.toml, src-tauri/tauri.conf.json and ui/package.json first (the app text reads Cargo.toml), then run this again." }
Say "selftest passed: $($st.Trim())"

function Sync-Helpers([bool]$Upload) {
  $list = (& (Join-Path $Root 'target/release/hana-editor.exe') --helpers-manifest | Out-String | ConvertFrom-Json)
  $want = @($list | Where-Object { $HelpersAllPlatforms -or $_.platform -eq 'windows' -or $_.platform -eq 'all' })
  Say "helper mirror: $($want.Count) pinned archives to check on $Url/editor/"
  $missing = 0
  foreach ($h in $want) {
    $has = $false
    try { $r = Invoke-WebRequest -Uri "$Url/editor/$($h.name)" -Method Head -UseBasicParsing; $has = ($r.StatusCode -eq 200) } catch { $has = $false }
    if ($has) { continue }
    $missing++
    $hostName = ([Uri]$h.url).Host
    if (-not $Upload) { Say "  would upload $($h.name)  (from $hostName)"; continue }
    $tmp = Join-Path $Work $h.name
    try { Invoke-WebRequest -Uri $h.url -OutFile $tmp -UseBasicParsing } catch { Die "could not download $($h.what) from $hostName ($($h.url)): $($_.Exception.Message)" }
    if ($h.hashKind -eq 'sha256') { $got = (Get-FileHash $tmp -Algorithm SHA256).Hash.ToLower() }
    else { $sha = [Security.Cryptography.SHA512]::Create(); $fs = [IO.File]::OpenRead($tmp); try { $got = 'sha512-' + [Convert]::ToBase64String($sha.ComputeHash($fs)) } finally { $fs.Dispose() } }
    # npm pins are SRI strings ("sha512-<base64>"): $got carries the same prefix. sha256 pins are lower-case hex.
    if ($got -ne $h.hash.ToLower() -and $got -ne $h.hash) { Remove-Item $tmp; Die "the file from $hostName for $($h.name) does not match its pinned checksum; nothing was uploaded." }
    RemotePut $tmp "editor/$($h.name)"
    Remove-Item $tmp
    Say "  uploaded $($h.name)"
  }
  if ($missing -eq 0) { Say 'helper mirror: everything is already on the site.' }
}

$Setup = Join-Path $Work "HanaEditor-$Version-setup.exe"
Copy-Item $Built.FullName $Setup
$Size = (Get-Item $Setup).Length
Say ("installer {0} ({1:N1} MB)" -f (Split-Path $Setup -Leaf), ($Size / 1e6))
if ($DryRun) { Sync-Helpers $false; Say "dry run: built and tested, uploaded nothing. Installer kept at $Setup"; exit 0 }
Sync-Helpers $true

# 6. upload the file first, then the feed (the page only lists a build once its file is there)
$Rel = "editor/files/$Version/HanaEditor-$Version-setup.exe"
RemotePut $Setup $Rel
# merge this platform into the feeds (read again just before writing). The in-app updater reads latest-windows-x86_64.json
# first and latest.json after it.
RemoteGet 'editor/builds.json' (Join-Path $Work 'builds.json')
RemoteGet 'editor/latest.json' (Join-Path $Work 'latest.json')
RemoteGet "editor/latest-$Platform.json" (Join-Path $Work 'latest-own.json')
$PubDate = [DateTimeOffset]::UtcNow.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'")
$opts = [ordered]@{ dir = "$Work"; host = $Url; version = $Version; builtAt = $CommitTime; pubDate = $PubDate; commit = $Commit; notes = @($Notes); platform = $Platform
  installer = [ordered]@{ file = $Rel; size = $Size }; updater = [ordered]@{ file = $Rel; signature = $Signature } }
$optsFile = Join-Path $Work 'opts.json'
[IO.File]::WriteAllText($optsFile, ($opts | ConvertTo-Json -Depth 6), $Utf8)
$pruneJson = (& node $Lib merge $optsFile) -join "`n"
if ($LASTEXITCODE -ne 0) { Die "merging the feeds failed; the installer is uploaded but no feed changed." }
RemotePut (Join-Path $Work 'latest-own.json.new') "editor/latest-$Platform.json"
if (Test-Path (Join-Path $Work 'latest.json.new')) { RemotePut (Join-Path $Work 'latest.json.new') 'editor/latest.json' }
RemotePut (Join-Path $Work 'builds.json.new') 'editor/builds.json'
foreach ($v in @(ConvertFrom-Json $pruneJson | ForEach-Object { $_ })) { Say "removing old build $v"; Remote "rm -rf '$SiteDir/editor/files/$v'" | Out-Null }
Say "published $Version to $Url/?app=editor"
