<#
.SYNOPSIS
Essai d'une appli élevée en permanence (décision 0017), sur une machine jetable qui tourne en administrateur (la CI).

.DESCRIPTION
Fichier du dépôt modèle seulement : init.ps1 retire tools\essais\ de l'appli créée. Lancé par
tools\tester-squelettes.ps1, sur l'appli « Essai » qu'il vient de créer ; il peut se lancer seul sur la CI.

Il passe l'appli en « élevée en permanence », la compile et l'empaquette, puis joue, dans la vraie fenêtre, par
l'accessibilité de Windows :
  1. l'exe ne demande pas les droits administrateur dans son manifeste (décision 0018) ;
  2. à côté de bibliothèques illisibles, « Installer » la range dans Program Files et la relance de là ;
  3. « Démarrer avec Windows » inscrit l'exe installé, sans tâche pour une appli sans opération élevée ;
  4. « Désinstaller » retire le dossier de Program Files et l'inscription, et garde les données.

La machine d'essai tourne en administrateur sans jeton filtré : l'interface y a les droits. Que l'interface sans droits
s'ouvre et parle au processus élevé ne se prouve que sur un vrai poste (docs/RECETTE.md).

Il écrit dans Program Files et dans le planificateur : il refuse de tourner hors de la CI.

    .\tools\essais\elevee.ps1 -Appli C:\chemin\de\l\appli\essai
#>
[CmdletBinding()]
param(
    # Le dossier de l'appli « Essai » créée par init.ps1.
    [Parameter(Mandatory)][string]$Appli,
    # Où enregistrer les captures de la fenêtre.
    [string]$Captures = (Join-Path $Appli '.work')
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($env:GITHUB_ACTIONS -ne 'true') { throw "Cet essai installe une appli dans Program Files : il ne tourne que sur la CI." }
$identite = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $identite.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw "Cet essai a besoin des droits administrateur." }

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type -Namespace AriaEssai -Name Fenetres -UsingNamespace System.Text -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint options);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
public struct Rect { public int Gauche, Haut, Droite, Bas; }
'@

$nomExe = 'Aria-Essai'
$programme = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) $nomExe
$donnees = Join-Path $env:USERPROFILE ".$nomExe"
$dossierCaptures = $Captures
$echecs = New-Object Collections.Generic.List[string]

function Verifier([bool]$condition, [string]$message) {
    if ($condition) { Write-Host "  ok    élevée : $message" }
    else { Write-Host "  ÉCHEC élevée : $message" -ForegroundColor Red; $script:echecs.Add($message) }
}

# Attend qu'une condition soit vraie, et dit si elle l'est devenue.
function Attendre([scriptblock]$condition, [int]$secondes = 30) {
    $limite = (Get-Date).AddSeconds($secondes)
    while ((Get-Date) -lt $limite) {
        if (& $condition) { return $true }
        Start-Sleep -Milliseconds 500
    }
    return $false
}

function Lire-Processus { @(Get-Process -Name $nomExe -ErrorAction SilentlyContinue) }

# Le code de sortie de l'exe lancé par « --quitter ».
function Lancer-Seul([string]$exe) {
    $p = Start-Process -FilePath $exe -ArgumentList '--quitter' -PassThru
    if ($p.WaitForExit(20000)) { return ('0x{0:X8}' -f $p.ExitCode) }
    # Où en était-il ? Ses dernières bibliothèques chargées le disent.
    try {
        $p.Refresh()
        Write-Host "        $($p.Threads.Count) fil(s), bibliothèques : $(@($p.Modules | ForEach-Object { $_.ModuleName }) -join ', ')"
    }
    catch { Write-Host "        bibliothèques illisibles : $_" }
    $p.Kill()
    return "ne s'arrête pas"
}

# La fenêtre de l'appli, la plus grande si elle en a plusieurs (l'icône de notification a la sienne) ; $null sinon.
function Lire-Fenetre {
    $trouvee = $null
    $surface = 0
    foreach ($p in (Lire-Processus)) {
        $siennes = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ProcessIdProperty), $p.Id
        try {
            foreach ($f in [Windows.Automation.AutomationElement]::RootElement.FindAll([Windows.Automation.TreeScope]::Children, $siennes)) {
                $cadre = $f.Current.BoundingRectangle
                if (-not $cadre.IsEmpty -and $cadre.Width * $cadre.Height -gt $surface) {
                    $surface = $cadre.Width * $cadre.Height
                    $trouvee = $f
                }
            }
        }
        # Une fenêtre a pu se fermer pendant la lecture : les autres comptent.
        catch { continue }
    }
    return $trouvee
}

# Les éléments de la fenêtre qui portent ce nom (une expression régulière) et qu'on peut actionner.
function Chercher([string]$nom) {
    $fenetre = Lire-Fenetre
    if ($null -eq $fenetre) { return @() }
    try {
        return @($fenetre.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) |
            Where-Object { $_.Current.Name -match $nom -and $_.Current.ControlType.ProgrammaticName -match 'Button|CheckBox' })
    }
    # La fenêtre a pu se fermer pendant la lecture.
    catch { return @() }
}

# Actionne le dernier élément de ce nom : un dialogue vient après la page qu'il recouvre.
function Cliquer([string]$nom, [int]$secondes = 45) {
    if (-not (Attendre { @(Chercher $nom).Count -gt 0 } $secondes)) {
        Photographier "introuvable"
        Verifier $false "« $nom » est dans la fenêtre"
        return $false
    }
    $element = @(Chercher $nom)[-1]
    $motif = $null
    if ($element.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$motif)) { $motif.Toggle() }
    elseif ($element.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$motif)) { $motif.Invoke() }
    Write-Host "        clic : $nom"
    Start-Sleep -Seconds 2
    return $true
}

function Photographier([string]$nom) {
    try {
        $fenetre = Lire-Fenetre
        if ($null -eq $fenetre) { return }
        $h = [IntPtr]$fenetre.Current.NativeWindowHandle
        $r = New-Object AriaEssai.Fenetres+Rect
        [void][AriaEssai.Fenetres]::GetWindowRect($h, [ref]$r)
        $image = New-Object Drawing.Bitmap ($r.Droite - $r.Gauche), ($r.Bas - $r.Haut)
        $dessin = [Drawing.Graphics]::FromImage($image)
        $dc = $dessin.GetHdc()
        [void][AriaEssai.Fenetres]::PrintWindow($h, $dc, 2)
        $dessin.ReleaseHdc($dc)
        New-Item -ItemType Directory -Path $dossierCaptures -Force | Out-Null
        $image.Save((Join-Path $dossierCaptures "elevee-$nom.png"))
        $dessin.Dispose(); $image.Dispose()
    }
    catch { Write-Host "        capture impossible : $_" }
}

function Lire-Journal {
    $journal = Join-Path $donnees 'journal.json'
    if (-not (Test-Path -LiteralPath $journal)) { return @() }
    return @([IO.File]::ReadAllText($journal, [Text.Encoding]::UTF8) | ConvertFrom-Json | ForEach-Object { $_ })
}

function Compter-Interface { @(Lire-Journal | Where-Object { $_.bilan -eq 'interface montée' }).Count }

# Ce que `Run` lancera pour l'appli, ou rien.
function Lire-Demarrage {
    $cle = Get-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue
    if ($cle -and $cle.PSObject.Properties[$nomExe]) { $cle.$nomExe } else { $null }
}

function Lire-Tache { @(Get-ScheduledTask | Where-Object { @($_.Actions | Where-Object { $_.PSObject.Properties['Execute'] -and $_.Execute -like "*$nomExe.exe*" }).Count -gt 0 }) }

function Remplacer([string]$relatif, [string]$avant, [string]$apres) {
    $chemin = Join-Path $Appli $relatif
    $texte = [IO.File]::ReadAllText($chemin, [Text.Encoding]::UTF8)
    if (-not $texte.Contains($avant)) { throw "$relatif : « $avant » est introuvable." }
    [IO.File]::WriteAllText($chemin, $texte.Replace($avant, $apres), (New-Object Text.UTF8Encoding $false))
}

$hote = (Get-Process -Id $PID).Path
try {
    Lire-Processus | Stop-Process -Force -ErrorAction SilentlyContinue

    Remplacer 'appli\build.rs' 'ELEVEE_EN_PERMANENCE: bool = false' 'ELEVEE_EN_PERMANENCE: bool = true'
    Remplacer 'appli\src\main.rs' 'fn main() {' "fn main() {`n    fenetre::proteger_lancement();"
    Remplacer 'appli\src\main.rs' '.menu_icone(MENU_ICONE),' ".menu_icone(MENU_ICONE)`n        .elevee_en_permanence(),"
    Remplacer 'appli\Cargo.toml' 'features = ["fenetre"]' 'features = ["fenetre", "droits"]'
    & $hote -NoProfile -ExecutionPolicy Bypass -File (Join-Path $Appli 'build.ps1') | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "L'appli élevée ne se compile pas." }
    $exe = Join-Path $Appli ".work\sortie\$nomExe.exe"
    $octets = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($exe))
    Verifier ($octets -notmatch 'requestedExecutionLevel level="requireAdministrator"') "l'exe ne demande pas les droits administrateur"

    # Comme un utilisateur : le zip décompressé, hors du dossier temporaire.
    Remove-Item -LiteralPath (Join-Path $Appli '.work\release') -Recurse -Force -ErrorAction SilentlyContinue
    & $hote -NoProfile -ExecutionPolicy Bypass -File (Join-Path $Appli 'tools\empaqueter.ps1') | Out-Host
    $zip = @(Get-ChildItem -LiteralPath (Join-Path $Appli '.work\release') -Filter '*.zip')[0]
    $dossierZip = Join-Path $env:USERPROFILE 'aria-essai-elevee'
    Remove-Item -LiteralPath $dossierZip -Recurse -Force -ErrorAction SilentlyContinue
    Expand-Archive -LiteralPath $zip.FullName -DestinationPath $dossierZip
    $exeZip = @(Get-ChildItem -LiteralPath $dossierZip -Recurse -Filter "$nomExe.exe")[0].FullName

    # Sans appli ouverte, « --quitter » démarre l'exe puis l'arrête, sans fenêtre.
    Verifier ((Lancer-Seul $exeZip) -eq '0x00000000') "l'exe démarre, et s'arrête par --quitter"
    # Des fichiers illisibles, du nom de bibliothèques de Windows, à côté de l'exe téléchargé : aucun ne doit être chargé.
    $noms = 'dxgi', 'd3d11', 'dwmapi', 'uxtheme', 'version', 'dbghelp', 'secur32', 'sspicli', 'bcrypt',
        'cryptbase', 'cryptsp', 'userenv', 'propsys', 'winmm', 'iphlpapi', 'dnsapi', 'wtsapi32', 'ncrypt', 'netapi32',
        'powrprof', 'ntmarta', 'profapi', 'dwrite', 'dcomp', 'wintrust', 'urlmon', 'winhttp', 'oleacc', 'msimg32',
        'windowscodecs', 'textshaping', 'coremessaging', 'kernel.appcore', 'wldp', 'mswsock'
    $faux = @($noms | ForEach-Object { Join-Path (Split-Path -Parent $exeZip) "$_.dll" })
    $faux | ForEach-Object { [IO.File]::WriteAllText($_, 'illisible') }
    $ignorees = (Lancer-Seul $exeZip) -eq '0x00000000'
    Verifier $ignorees "aucune bibliothèque posée à côté de l'exe n'est chargée"
    if (-not $ignorees) {
        # Laquelle ? Une par une, puis l'essai continue sans elles.
        $faux | Remove-Item
        foreach ($fichier in $faux) {
            [IO.File]::WriteAllText($fichier, 'illisible')
            $code = Lancer-Seul $exeZip
            if ($code -ne '0x00000000') { Write-Host "        chargée : $(Split-Path -Leaf $fichier) ($code)" }
            Remove-Item -LiteralPath $fichier
        }
    }

    # 1. Installation.
    $avant = Compter-Interface
    $lancee = Start-Process -FilePath $exeZip -PassThru
    $ouverte = Cliquer '^Installer$' 60
    if (-not $ouverte) {
        Write-Host "        exe : $(if ($lancee.HasExited) { 'arrêté, code 0x{0:X8}' -f $lancee.ExitCode } else { "ouvert, fenêtre « $($lancee.MainWindowTitle) »" })"
        Get-WinEvent -FilterHashtable @{ LogName = 'Application', 'System'; Level = 1, 2, 3, 4; StartTime = (Get-Date).AddMinutes(-3) } -ErrorAction SilentlyContinue |
            Where-Object { $_.Message -match $nomExe } | Select-Object -First 5 | ForEach-Object { Write-Host "        $($_.ProviderName) : $($_.Message)" }
    }
    if ($ouverte) {
        $installee = Attendre { @(Lire-Processus | Where-Object { $_.Path -like "$programme\*" }).Count -gt 0 } 60
        if (-not $installee) { Photographier 'installation' }
        Verifier $installee "« Installer » la range dans Program Files et la relance de là"
        Verifier (Test-Path -LiteralPath (Join-Path $programme 'fichiers.txt')) "ses fichiers sont dans $programme"
        Verifier (-not (Test-Path -LiteralPath "$programme.precedent")) "rien n'est mis de côté à une première installation"
        Verifier (Attendre { (Compter-Interface) -gt $avant } 60) "elle monte son interface depuis Program Files"
        Photographier 'ouverte'

        # 2. Démarrage avec Windows.
        if (@(Chercher '^Passer$').Count -gt 0) { $null = Cliquer '^Passer$' }
        $null = Cliquer '^Paramètres$'
        Photographier 'parametres'
        if (Cliquer '^Démarrer avec Windows') {
            Verifier (Attendre { (Lire-Demarrage) -like "*$programme\$nomExe.exe*" } 15) "« Démarrer avec Windows » inscrit l'exe de Program Files"
            Verifier (@(Lire-Tache).Count -eq 0) "aucune tâche planifiée sans opération élevée"
        }
        # 3. Désinstallation, les données gardées.
        if ((Cliquer '^Paramètres$') -and (Cliquer '^Désinstaller$') -and (Cliquer '^Désinstaller$')) {
            Photographier 'desinstallation'
            $null = Cliquer "^Fermer l.appli$"
            Verifier (Attendre { @(Lire-Processus).Count -eq 0 } 30) "elle se ferme après la désinstallation"
            Verifier (Attendre { -not (Test-Path -LiteralPath $programme) } 60) "son dossier de Program Files est retiré"
            Verifier ($null -eq (Lire-Demarrage)) "son inscription au démarrage est retirée"
            Verifier (Test-Path -LiteralPath (Join-Path $donnees 'journal.json')) "les données sont gardées"
        }
    }
}
finally {
    Write-Host '        journal de l''appli élevée :'
    Lire-Journal | Select-Object -Last 14 | ForEach-Object { Write-Host "          $($_.type) : $($_.bilan)" }
    Lire-Processus | Stop-Process -Force -ErrorAction SilentlyContinue
}

if ($echecs.Count -gt 0) {
    Write-Host "Appli élevée : $($echecs.Count) contrôle(s) manqué(s)." -ForegroundColor Red
    exit 1
}
Write-Host "Appli élevée : tout passe." -ForegroundColor Cyan
exit 0
