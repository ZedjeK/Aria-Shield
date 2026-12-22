<#
.SYNOPSIS
Compile Aria Shield en un exe portable, dans .work\sortie\.

.DESCRIPTION
Compile l'interface (Svelte, dans interface\dist), puis l'exe Rust qui l'embarque : Aria-Shield.exe, avec à côté de lui
le pilote WireGuard, le résolveur Unbound et l'installeur de Tor Browser, rien d'autre à installer. L'exe s'appuie sur WebView2, déjà présent sous
Windows 11. Ne demande pas les droits administrateur et ne lance rien. Les versions des outils vont dans
.work\outils.txt, que tools\empaqueter.ps1 recopie dans BUILDINFO.txt.

    .\build.ps1
#>
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$racine = $PSScriptRoot
foreach ($outil in 'cargo', 'rustc', 'npm', 'node') {
    if (-not (Get-Command $outil -ErrorAction SilentlyContinue)) {
        throw "$outil est introuvable : installe Rust (rustup) et Node.js."
    }
}

# Les applis Aria se compilent pour Windows x64 avec MSVC (décision 0010). Un Rust installé en GNU échoue plus loin,
# sur un outil absent (dlltool) : on le dit tout de suite, avec la réparation.
if ($env:OS -eq 'Windows_NT') {
    $hoteRust = ((& rustc -vV) | Select-String '^host:\s*(\S+)').Matches | ForEach-Object { $_.Groups[1].Value }
    if ($hoteRust -and $hoteRust -notlike '*-windows-msvc') {
        throw ("Rust est installé pour $hoteRust ; les applis Aria demandent MSVC. Installe les Build Tools de " +
            "Visual Studio (composants VC.Tools.x86.x64 et un SDK Windows 11), puis : " +
            'rustup set default-host x86_64-pc-windows-msvc')
    }
}

$work = Join-Path $racine '.work'
$sortie = Join-Path $work 'sortie'
# Les fichiers joints à la release en plus du zip (tools\release-en-plus.txt) : ce script les pose ici, avant de
# compiler l'exe s'il doit porter leur taille et leur empreinte. Ils sont publiés tels quels.
$enPlus = Join-Path $work 'en-plus'
# Une jonction à la place d'un de ces dossiers mènerait la suppression qui suit hors du dépôt.
foreach ($d in $work, $sortie, $enPlus) {
    if ((Test-Path -LiteralPath $d) -and ((Get-Item -LiteralPath $d -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "$d est un lien ou une jonction : rien n'est supprimé. Retire-le, puis relance."
    }
}
foreach ($d in $sortie, $enPlus) { if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force } }
New-Item -ItemType Directory -Path $sortie -Force | Out-Null

# Lance un programme natif et s'arrête s'il échoue. Sous PowerShell 5.1, sa sortie d'erreur redirigée (cargo y écrit
# sa progression) arrêterait le script : on lit son code de retour à la place.
function Lancer([string]$quoi, [scriptblock]$commande) {
    $ErrorActionPreference = 'Continue'
    & $commande
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { throw "$quoi a échoué (code $code)." }
}

# Lit la version d'un outil sans jamais faire échouer le build.
function Version-De([scriptblock]$commande) {
    $ErrorActionPreference = 'Continue'
    $texte = "$(& $commande 2>$null)".Trim()
    $ErrorActionPreference = 'Stop'
    if ($texte) { return $texte }
    return 'inconnue'
}

Push-Location -LiteralPath (Join-Path $racine 'interface')
try {
    Lancer "L'installation des paquets de l'interface" { npm ci --no-audit --no-fund }
    Lancer "La compilation de l'interface" { npm run build }
}
finally { Pop-Location }

Push-Location -LiteralPath $racine
try {
    # custom-protocol : l'interface est embarquée dans l'exe au lieu d'être chargée depuis le serveur de développement.
    Lancer "La compilation d'Aria Shield" { cargo build --release --locked -p aria-appli --features custom-protocol }
}
finally { Pop-Location }

$cible = Join-Path $racine 'target'
if ($env:CARGO_TARGET_DIR) { $cible = $env:CARGO_TARGET_DIR }
$compile = Join-Path $cible 'release\aria-appli.exe'
if (-not (Test-Path -LiteralPath $compile)) { throw "aria-appli.exe est absent de $cible\release après la compilation." }
$exe = Join-Path $sortie 'Aria-Shield.exe'
Copy-Item -LiteralPath $compile -Destination $exe

# Le pilote WireGuard, à plat à côté de l'exe (décision 0020) : la DLL officielle 1.1, gardée dans le dépôt, sous
# l'empreinte que l'appli déclare. Une autre empreinte, et l'appli installée ne pourrait plus s'élever.
$pilote = Join-Path $racine 'appli\pilote\wireguard.dll'
$attendue = 'b1b85e072c45d81358be29d94c599dc76652f912be8c0f0a41e2d5d89a6461d3'
if (-not (Test-Path -LiteralPath $pilote) -or (Get-FileHash -LiteralPath $pilote -Algorithm SHA256).Hash -ne $attendue) {
    throw "appli\pilote\wireguard.dll est absente ou n'a pas l'empreinte attendue : reprends-la de git."
}
Copy-Item -LiteralPath $pilote -Destination (Join-Path $sortie 'wireguard.dll')

# Unbound, à plat à côté de l'exe : l'exe officiel 1.26.1, gardé compressé dans le dépôt. L'appli vérifie son empreinte
# avant chaque lancement ; on la vérifie aussi ici.
$archive = Join-Path $racine 'appli\unbound\unbound.exe.gz'
$unbound = Join-Path $sortie 'unbound.exe'
$lu = [IO.File]::OpenRead($archive)
try {
    $gz = New-Object IO.Compression.GZipStream($lu, [IO.Compression.CompressionMode]::Decompress)
    $ecrit = [IO.File]::Create($unbound)
    try { $gz.CopyTo($ecrit) }
    finally { $ecrit.Dispose(); $gz.Dispose() }
}
finally { $lu.Dispose() }
if ((Get-FileHash -LiteralPath $unbound -Algorithm SHA256).Hash -ne '8fd7f2d2ad66261ea09e345dd0ffcde7428c404f474fcf459ef6c3d05470fa24') {
    throw "unbound.exe n'a pas l'empreinte attendue : reprends appli\unbound\unbound.exe.gz de git."
}

# Tor Browser : l'installeur officiel, à côté de l'exe. Téléchargé une fois dans .work\tor\ puis vérifié par son
# empreinte, relevée après contrôle de sa signature PGP ; l'appli revérifie la signature avant de l'exécuter.
$versionTor = '15.0.24'
$empreinteTor = 'a549824c31dd9ee8143ecc6bc97b8f2d5fd5cba8b13f528f1444a0b769758c6c'
$nomTor = "tor-browser-windows-x86_64-portable-$versionTor.exe"
$cacheTor = Join-Path $work "tor\$versionTor"
$tor = Join-Path $cacheTor $nomTor
if (-not (Test-Path -LiteralPath $tor) -or -not (Test-Path -LiteralPath "$tor.asc")) {
    New-Item -ItemType Directory -Path $cacheTor -Force | Out-Null
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    # Le serveur principal ne garde que les dernières versions ; les autres passent à l'archive.
    $bases = @(
        "https://dist.torproject.org/torbrowser/$versionTor",
        "https://archive.torproject.org/tor-package-archive/torbrowser/$versionTor"
    )
    Write-Host "Téléchargement de Tor Browser $versionTor (environ 110 Mo)"
    $pris = $false
    foreach ($base in $bases) {
        try {
            Invoke-WebRequest -Uri "$base/$nomTor.asc" -OutFile "$tor.asc" -UseBasicParsing
            Invoke-WebRequest -Uri "$base/$nomTor" -OutFile $tor -UseBasicParsing
            $pris = $true
            break
        }
        catch { Write-Host "  pas sur $base" }
    }
    if (-not $pris) { throw "Tor Browser $versionTor n'a pas pu être téléchargé." }
}
if ((Get-FileHash -LiteralPath $tor -Algorithm SHA256).Hash -ne $empreinteTor) {
    throw "L'installeur de Tor Browser n'a pas l'empreinte attendue : supprime $cacheTor et relance."
}
Copy-Item -LiteralPath $tor -Destination (Join-Path $sortie 'tor-browser-installer.exe')
Copy-Item -LiteralPath "$tor.asc" -Destination (Join-Path $sortie 'tor-browser-installer.exe.asc')

$outils = @(
    "Rust : $(Version-De { rustc --version })",
    "Cargo : $(Version-De { cargo --version })",
    "Node.js : $(Version-De { node --version })",
    "npm : $(Version-De { npm --version })"
)
[IO.File]::WriteAllLines((Join-Path $work 'outils.txt'), [string[]]$outils, (New-Object Text.UTF8Encoding($false)))
Write-Host "Prêt : $exe ($([math]::Round((Get-Item -LiteralPath $exe).Length / 1MB, 1)) Mo)"
