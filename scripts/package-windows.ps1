# Zip portabel Recco untuk Windows. EKSPERIMENTAL: belum pernah dijalankan di perangkat Windows, belum diuji di CI.
#
# Pemakaian (di shell MSYS2 UCRT64 atau PowerShell dengan prefix MSYS2):
#   pwsh scripts/package-windows.ps1 -Exe target/release/recco-windows.exe -Prefix C:/msys64/ucrt64 -Out dist/windows
#
# Isi zip mengikuti tata letak prefix agar GTK dan GStreamer menemukan berkasnya relatif terhadap bin\:
#   bin\recco.exe, DLL yang dibutuhkan (dicari dengan objdump), bin\gdbus.exe
#   lib\gstreamer-1.0\ plugin dari packaging/windows/plugins.txt saja (tanpa x264, libav, fdk-aac; ADR-0004 K2)
#   libexec\gstreamer-1.0\gst-plugin-scanner.exe
#   lib\gdk-pixbuf-2.0\ loader dan cache
#   share\glib-2.0\schemas (dikompilasi), share\icons\Adwaita dan hicolor
# Tanpa penandatanganan kode: Windows SmartScreen akan memperingatkan saat pertama dibuka.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Prefix,
    [Parameter(Mandatory = $true)][string]$Out
)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$Prefix = (Resolve-Path $Prefix).Path
if (-not (Test-Path $Exe)) { throw "binary tidak ditemukan: $Exe" }
$objdump = Join-Path $Prefix 'bin/objdump.exe'
if (-not (Test-Path $objdump)) { throw "objdump tidak ada di $Prefix\bin (pasang mingw-w64-ucrt-x86_64-binutils)" }

$version = (cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json).packages |
    Where-Object { $_.name -eq 'recco-windows' } | Select-Object -ExpandProperty version
$name = "recco-windows-x86_64-$version-EKSPERIMENTAL-belum-diuji"
$stage = Join-Path $Out $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
$bin = Join-Path $stage 'bin'
New-Item -ItemType Directory -Force -Path $bin, (Join-Path $stage 'lib/gstreamer-1.0'), (Join-Path $stage 'libexec/gstreamer-1.0') | Out-Null

# DLL yang dibutuhkan berkas $f, secara rekursif; hanya yang ada di prefix (DLL sistem Windows tidak disalin).
$copied = @{}
function Copy-Deps([string]$f) {
    $names = & $objdump -p $f | Select-String 'DLL Name: (.+)$' | ForEach-Object { $_.Matches[0].Groups[1].Value.Trim() }
    foreach ($n in $names) {
        $key = $n.ToLowerInvariant()
        if ($copied.ContainsKey($key)) { continue }
        $src = Join-Path $Prefix "bin/$n"
        if (-not (Test-Path $src)) { continue }
        $copied[$key] = $true
        Copy-Item $src $bin
        Copy-Deps $src
    }
}

Copy-Item $Exe (Join-Path $bin 'recco.exe')
Copy-Deps (Join-Path $bin 'recco.exe')
foreach ($tool in @('gdbus.exe')) {
    $p = Join-Path $Prefix "bin/$tool"
    if (Test-Path $p) { Copy-Item $p $bin; Copy-Deps $p }
}

# Plugin GStreamer dari daftar izin saja.
$missing = @()
foreach ($line in Get-Content (Join-Path $root 'packaging/windows/plugins.txt')) {
    $l = $line.Trim()
    if ($l -eq '' -or $l.StartsWith('#')) { continue }
    $optional = $l.EndsWith('?')
    $p = $l.TrimEnd('?')
    $src = Join-Path $Prefix "lib/gstreamer-1.0/libgst$p.dll"
    if (Test-Path $src) {
        Copy-Item $src (Join-Path $stage 'lib/gstreamer-1.0')
        Copy-Deps $src
    } elseif (-not $optional) {
        $missing += $p
    }
}
if ($missing.Count -gt 0) { throw "plugin wajib tidak ada: $($missing -join ', ')" }
foreach ($bad in @('x264', 'libav', 'fdkaac', 'openh264', 'avcodec')) {
    if (Get-ChildItem -Recurse $stage -Filter "*$bad*" -ErrorAction SilentlyContinue) {
        throw "berkas $bad ikut terbundel; zip ini tidak boleh memuatnya (ADR-0004 K2)"
    }
}
$scanner = Join-Path $Prefix 'libexec/gstreamer-1.0/gst-plugin-scanner.exe'
if (Test-Path $scanner) { Copy-Item $scanner (Join-Path $stage 'libexec/gstreamer-1.0') }

# gdk-pixbuf (ikon PNG/SVG), skema GSettings, dan ikon.
$pixbuf = Join-Path $Prefix 'lib/gdk-pixbuf-2.0'
if (Test-Path $pixbuf) {
    Copy-Item -Recurse $pixbuf (Join-Path $stage 'lib/gdk-pixbuf-2.0')
    Get-ChildItem -Recurse (Join-Path $stage 'lib/gdk-pixbuf-2.0') -Filter *.dll | ForEach-Object { Copy-Deps $_.FullName }
}
$schemas = Join-Path $stage 'share/glib-2.0/schemas'
New-Item -ItemType Directory -Force -Path $schemas | Out-Null
Copy-Item (Join-Path $Prefix 'share/glib-2.0/schemas/*.xml') $schemas
& (Join-Path $Prefix 'bin/glib-compile-schemas.exe') $schemas
foreach ($theme in @('Adwaita', 'hicolor')) {
    $t = Join-Path $Prefix "share/icons/$theme"
    if (Test-Path $t) { Copy-Item -Recurse $t (Join-Path $stage "share/icons/$theme") }
}
Copy-Item (Join-Path $root 'LICENSE') $stage

@"
Recco $version untuk Windows - EKSPERIMENTAL, BELUM DIUJI DI PERANGKAT.
Dibangun dari commit $(git rev-parse HEAD) dengan $(rustc --version).
Tidak ditandatangani: Windows SmartScreen akan menampilkan peringatan. Pilih "Info selengkapnya", lalu "Tetap jalankan".
Codec: tanpa x264, libav/FFmpeg, fdk-aac, dan openh264. H.264/AAC hanya lewat encoder Windows atau driver.
Jalankan bin\recco.exe.
"@ | Set-Content -Encoding utf8 (Join-Path $stage 'BACA-INI.txt')

$zip = Join-Path $Out "$name.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $stage -DestinationPath $zip
(Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant() + "  $name.zip" | Set-Content -Encoding ascii "$zip.sha256"
Write-Output $zip
