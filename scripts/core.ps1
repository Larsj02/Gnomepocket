# Loads the emulator core melonDS DS (GPL-3.0, https://github.com/JesseTG/melonds-ds) and checks it.
$ErrorActionPreference = "Stop"
$version = "v1.4.0"
$sum = "f03af0318fee91a83880f438b369a1368fea6b5c1524a09dde849ca8fa68603f"
$vendor = Join-Path $PSScriptRoot "..\vendor"
$zip = Join-Path $env:TEMP "melondsds-$version.zip"
Invoke-WebRequest "https://github.com/JesseTG/melonds-ds/releases/download/$version/melondsds_libretro-win32-x86_64-Release.zip" -OutFile $zip -UseBasicParsing
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $sum) { throw "The download is not the file we know." }
$out = Join-Path $env:TEMP "melondsds-$version"
Expand-Archive $zip $out -Force
New-Item -ItemType Directory -Force $vendor | Out-Null
Copy-Item (Get-ChildItem $out -Recurse -Include melondsds_libretro.dll, melondsds-LICENSE.txt).FullName $vendor
"vendor\melondsds_libretro.dll is ready."

# The cores of the other consoles, built by libretro. There they are replaced every day, so only the builds that we have tested pass.
# If one is gone, take it from an older copy of `vendor`, or build it from this commit and test it again.
$cores = @(
    @{ name = "mgba"; repo = "libretro/mgba"; commit = "0756cfb071bf1031b60777cfa02efa360a015c32"; licenses = "LICENSE", "res/licenses/inih.txt"; sum = "f78163efc6c3bdadb1cf95d5d79200ebc3dddd4e2da6cbea68eebde407026697" }
    @{ name = "mesen"; repo = "libretro/Mesen"; commit = "db07fcfce6"; licenses = @("LICENSE"); sum = "802dc2ffba51d956c4282e5c75eee4b05560f628eb46772e8448c82b96288415" }
    @{ name = "blastem"; repo = "libretro/blastem"; commit = "efdf9c9018"; licenses = "COPYING", "libchdr/LICENSE.txt", "lzma/LICENSE.txt", "zlib/LICENSE"; sum = "6385b1e4c5d3f6c1d52abae1cf95c3853075fe94fc1e2e537ef053b8c06f1ee9" }
    @{ name = "geargrafx"; repo = "drhelius/Geargrafx"; commit = "cf270bb"; licenses = "LICENSE", "THIRD_PARTY.md", "src/LICENSE-PCECD_seek.txt", "platforms/shared/dependencies/libchdr/LICENSE.txt", "platforms/shared/dependencies/lzma/LICENSE", "platforms/shared/dependencies/minivorbis/LICENSE.txt", "platforms/shared/dependencies/qon/LICENSE.MIT", "platforms/shared/dependencies/zstd/LICENSE"; sum = "129d65f541d1be4e308b3dfdb8cd524d54a91a7036942e43eeeb4fbe4fbd0a4b" }
)
# The license of a core, and those of the parts inside
function Save-Licenses($name, $repo, $commit, $files) {
    $texts = foreach ($file in $files) {
        "==== https://github.com/$repo/blob/$commit/$file`n`n" + (New-Object Net.WebClient -Property @{ Encoding = [Text.Encoding]::UTF8 }).DownloadString("https://raw.githubusercontent.com/$repo/$commit/$file")
    }
    [IO.File]::WriteAllText((Join-Path (Resolve-Path $vendor) "$name-LICENSE.txt"), $texts -join "`n`n")
}
foreach ($core in $cores) {
    $file = Join-Path $vendor "$($core.name)_libretro.dll"
    if (-not (Test-Path $file)) {
        $zip = Join-Path $env:TEMP "$($core.name)_libretro.dll.zip"
        $out = Join-Path $env:TEMP "$($core.name)_libretro"
        Invoke-WebRequest "https://buildbot.libretro.com/nightly/windows/x86_64/latest/$($core.name)_libretro.dll.zip" -OutFile $zip -UseBasicParsing
        Expand-Archive $zip $out -Force
        if ((Get-FileHash "$out\$($core.name)_libretro.dll" -Algorithm SHA256).Hash -ne $core.sum) { throw "$($core.name): libretro has a newer build than the one we have tested." }
        Copy-Item "$out\$($core.name)_libretro.dll" $file
    }
    if ((Get-FileHash $file -Algorithm SHA256).Hash -ne $core.sum) { throw "$file is not the file we know." }
    Save-Licenses $core.name $core.repo $core.commit $core.licenses
    "vendor\$($core.name)_libretro.dll is ready."
}

# This one we build ourselves, because a part of it must not be used commercially.
if (-not (Test-Path "$vendor\gearsystem_libretro.dll")) { & "$PSScriptRoot\gearsystem\build.ps1" }
Save-Licenses "gearsystem" "drhelius/Gearsystem" "c7053efaeaa5194eabb02404ff03d4c109a2bfd1" @("LICENSE", "src/audio/COPYING.LESSER")

# The free game Delve by Michal Pandyra (MIT, https://github.com/pandymic/delve-nds). It comes with the app.
$games = New-Item -ItemType Directory -Force (Join-Path $vendor "games")
Invoke-WebRequest "https://github.com/pandymic/delve-nds/releases/download/v2.5.1/delve-v2.5.1.nds" -OutFile "$games\Delve.nds" -UseBasicParsing
if ((Get-FileHash "$games\Delve.nds" -Algorithm SHA256).Hash -ne "4957cf1c4094c66fbf898c1da2fe15a016a7ce2fa84840545340c185ba386815") { throw "This is not the Delve we know." }
Invoke-WebRequest "https://raw.githubusercontent.com/pandymic/delve-nds/v2.5.1/LICENSE" -OutFile "$games\Delve-LICENSE.txt" -UseBasicParsing
"vendor\games\Delve.nds is ready."
