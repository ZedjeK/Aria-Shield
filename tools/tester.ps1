<#
.SYNOPSIS
Tests du dépôt modèle : rejoue init.ps1 sur une stack d'essai, dans un dossier jetable.

.DESCRIPTION
Ce fichier est celui du dépôt modèle. Dans une appli, init.ps1 le remplace par le tester.ps1 de la stack choisie.

Douze scénarios, les six premiers, le neuvième et le onzième chacun dans sa propre copie du dépôt :
  1. init.ps1 réussit : marqueurs remplis, blocs de stack fusionnés, fichiers du modèle retirés ;
  2. un port déjà pris est refusé, sans rien modifier ;
  3. un arbre de travail modifié est refusé, sans rien modifier ;
  4. une promesse qui casserait un tableau ou un script est refusée ; la plus longue permise passe, et le Rust des
     squelettes la garde sur une ligne, à l'abri de rustfmt ;
  5. un dossier qui contient une jonction est refusé ;
  6. verifier-release.ps1 refuse une version incomplète et accepte une version complète, dont la liste des crates
     Rust à jour de Cargo.lock, et une version d'essai (vX.Y.Z-essai.N) ; le version.ps1 de la stack rust-tauri
     lit une version d'essai ;
  7. les actions recopiées dans les _socle\outils*.txt gardent le SHA épinglé dans les workflows ; setup-node lit la
     version exacte de Node.js dans le .node-version de la stack ; une release ne restaure aucun cache, avec les mêmes
     outils que les tests ;
  8. chaque script PowerShell du dépôt se lit sans erreur de syntaxe ;
  9. le socle commun (tools\socle.txt) : une appli fraîchement créée est à jour, une appli modifiée est signalée ;
  10. publier.ps1 : la touche Entrée ne confirme ni le tag ni la publication ;
  11. preparer-version.ps1 : dans le modèle et dans une appli, chaque numéro, verrou et fichier de version suit, rien
      n'est écrit avec -Montrer ni sur un dépôt modifié ;
  12. publier.ps1 refuse un zip qui ne contient pas exactement ce que dit fichiers.txt, aux chemins que l'appli
      déclare en plus (tools\zip-en-plus.txt) près.

Tous les scénarios tournent ; le code de retour est non nul si un seul contrôle est manqué.
#>
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$racine = Split-Path -Parent $PSScriptRoot
if (-not (Test-Path -LiteralPath (Join-Path $racine 'stacks') -PathType Container)) {
    throw "Ce tester.ps1 est celui du dépôt modèle, et stacks\ n'existe plus : la stack choisie aurait dû fournir le sien."
}

$hote = (Get-Process -Id $PID).Path
$echecs = New-Object Collections.Generic.List[string]
$copies = New-Object Collections.Generic.List[string]

function Verifier([bool]$condition, [string]$message) {
    if ($condition) { Write-Host "  ok    $message" }
    else { Write-Host "  ÉCHEC $message" -ForegroundColor Red; $script:echecs.Add($message) }
}

# Copie le dépôt (sans .git ni .work) dans un dossier jetable, y pose la stack d'essai et en fait un dépôt git propre.
function Nouvelle-Copie {
    $copie = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Path $copie | Out-Null
    $script:copies.Add($copie)
    Get-ChildItem -LiteralPath $racine -Force | Where-Object { $_.Name -notin '.git', '.work' } | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination $copie -Recurse -Force
    }
    Copy-Item -LiteralPath (Join-Path $racine 'tools\essais\stack-essai') -Destination (Join-Path $copie 'stacks\essai') -Recurse -Force
    Push-Location -LiteralPath $copie
    try {
        # Sous PowerShell 5.1, un simple avertissement de git sur sa sortie d'erreur arrêterait le script.
        $ErrorActionPreference = 'Continue'
        git init --quiet 2>&1 | Out-Null
        git add -A 2>&1 | Out-Null
        # Dépôt jetable : identité factice et pas de signature, rien de tout cela ne touche le vrai dépôt.
        git -c user.name=essai -c user.email=essai@example.invalid -c commit.gpgsign=false commit --quiet -m essai 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Impossible de préparer le dépôt d'essai dans $copie." }
    }
    finally { Pop-Location }
    return $copie
}

function Lancer-Init([string]$copie, [int]$port, [string]$promesse = 'Une appli pour essayer le modèle.') {
    & $hote -NoProfile -ExecutionPolicy Bypass -File (Join-Path $copie 'init.ps1') `
        -Nom Essai -Stack essai -Promesse $promesse -Symbole 'une clé' `
        -DemarrageAuto non -Port $port | Out-Host
    return $LASTEXITCODE
}

function Texte([string]$copie, [string]$relatif) {
    return [IO.File]::ReadAllText((Join-Path $copie $relatif), [Text.Encoding]::UTF8)
}

try {
    Write-Host "1. init.ps1 réussit"
    $c = Nouvelle-Copie
    # Un fichier écarté par .gitignore : init.ps1 ne doit pas y toucher.
    New-Item -ItemType Directory -Path (Join-Path $c '.work') | Out-Null
    [IO.File]::WriteAllText((Join-Path $c '.work\note.txt'), 'Aria-Modele {{NOM}}')
    $code = Lancer-Init $c 8123
    Verifier ($code -eq 0) "init.ps1 se termine sans erreur"
    Verifier ((Texte $c '.work\note.txt') -ceq 'Aria-Modele {{NOM}}') "un fichier ignoré par git n'est pas réécrit"
    Verifier (-not (Test-Path (Join-Path $c 'init.ps1'))) "init.ps1 s'est supprimé"
    Verifier (-not (Test-Path (Join-Path $c 'stacks'))) "stacks\ est supprimé"
    Verifier (-not (Test-Path (Join-Path $c 'tools\essais'))) "tools\essais\ est supprimé"
    Verifier (-not (Test-Path (Join-Path $c 'docs\PORTS.md'))) "le registre des ports n'est pas copié dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c 'tools\tester-squelettes.ps1'))) "les tests des squelettes ne sont pas copiés dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c '.github\workflows\squelettes.yml'))) "le workflow des squelettes n'est pas copié dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c 'docs\MODELE-JOURNAL.md'))) "le journal du modèle n'est pas copié dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c 'tools\etat-flotte.ps1'))) "l'état de la flotte n'est pas copié dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c 'docs\APPLIS.md'))) "la liste des applis n'est pas copiée dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c 'CLAUDE.md'))) "aucun CLAUDE.md dans l'appli"

    $restes = @(Get-ChildItem -LiteralPath $c -Recurse -File -Force |
        Where-Object { $_.FullName -notmatch '\\\.(git|work)\\' -and $_.Extension -notin '.png', '.ico' } |
        Where-Object { [IO.File]::ReadAllText($_.FullName) -match '\{\{[A-Z_]+\}\}|<<STACK:|MODELE:debut|<!-- (INSTALLATION|PORTABLE):|Aria-Modele' } |
        ForEach-Object { $_.FullName.Substring($c.Length + 1) })
    Verifier ($restes.Count -eq 0) "aucun marqueur ne reste ($($restes -join ', '))"

    Verifier ((Texte $c 'README.md').Contains('<h1 align="center">Aria Essai</h1>')) "le README porte le nom de l'appli"
    Verifier ((Texte $c 'README.md').Contains('Une appli pour essayer le modèle.')) "le README porte la promesse"
    Verifier ((Texte $c 'docs\FICHE.md').Contains("| Stack | Stack d'essai |")) "la fiche projet porte le nom de la stack"
    Verifier ((Texte $c 'docs\FICHE.md').Contains('| Port local (interface web) | 8123 |')) "la fiche projet porte le port"
    Verifier ((Texte $c 'docs\FICHE.md').Contains('| Installation | dans `%USERPROFILE%\.Aria-Essai\programme`')) "la fiche projet porte le dossier d'installation"
    Verifier ((Texte $c 'README.md').Contains('.Aria-Essai\programme')) "le README dit où l'appli s'installe"
    Verifier ((Texte $c '.github\release-notes.md').Contains('choisis « Installer »')) "les notes de version disent d'installer"
    Verifier ((Texte $c 'LICENSE').Contains("Copyright (c) $((Get-Date).Year) ZedjeK")) "la licence porte l'année en cours"
    Verifier ((Texte $c '.gitignore').Contains('essai-ignore/')) "le bloc de la stack est dans .gitignore"
    Verifier ((Texte $c '.gitattributes').Contains('*.essai text')) "le bloc de la stack est dans .gitattributes"
    Verifier ((Texte $c '.github\dependabot.yml').Contains('essai-ecosysteme')) "le bloc de la stack est dans dependabot.yml"
    Verifier (-not (Texte $c '.github\dependabot.yml').Contains('/stacks/')) "les blocs Dependabot des squelettes ne sont pas copiés dans l'appli"
    Verifier ((Texte $c '.github\workflows\tests.yml').Contains('Outils de la stack essai')) "les outils de la stack sont dans tests.yml"
    Verifier ((Texte $c '.github\workflows\tests.yml').Contains('runs-on: ubuntu-24.04')) "tests.yml tourne sur la machine demandée par la stack"
    Verifier ((Texte $c '.github\workflows\tests.yml').Contains('  tests: #')) "le job s'appelle toujours « tests »"
    Verifier ((Texte $c '.github\workflows\release.yml').Contains('Outils de release de la stack essai')) "les outils de release de la stack sont dans release.yml"
    Verifier (-not (Texte $c '.github\workflows\release.yml').Contains('Outils de la stack essai')) "release.yml ne prend pas les outils des tests, qui gardent leur cache"
    Verifier ((Texte $c '.github\workflows\release.yml').Contains('release/Aria-Essai-$version.zip')) "release.yml nomme le zip de l'appli"
    # Signature Authenticode (SignPath) : avant le zip, l'empreinte et l'attestation, et coupée sans SIGNPATH_ACTIF.
    $release = Texte $c '.github\workflows\release.yml'
    $iSignature = $release.IndexOf('signpath/github-action-submit-signing-request@')
    $iZip = $release.IndexOf('./tools/empaqueter.ps1')
    Verifier ($iSignature -gt 0 -and $iSignature -lt $iZip) "release.yml signe l'exe avant le zip, l'empreinte et l'attestation"
    Verifier ([regex]::Matches($release, "if: github\.event_name == 'push' && vars\.SIGNPATH_ACTIF == 'true'").Count -eq 3) "les trois étapes de signature : seulement sur un tag, et coupées sans SIGNPATH_ACTIF"
    Verifier ($release.Contains('.work/sortie/Aria-Essai.exe')) "release.yml signe l'exe de l'appli"
    Verifier ((Texte $c 'docs\POLITIQUE-SIGNATURE.md').Contains("L'exe d'Aria Essai est signé")) "la politique de signature porte le nom de l'appli"
    Verifier ((Texte $c '.github\workflows\codeql.yml').Contains('language: essai')) "le langage de la stack est dans codeql.yml"
    Verifier ((Texte $c 'LICENCES-TIERS.txt').Contains("Composant d'essai")) "les composants de la stack sont dans LICENCES-TIERS.txt"
    Verifier (Test-Path (Join-Path $c '.github\pull_request_template.md')) "le modèle de PR est copié dans l'appli"
    Verifier ((Texte $c '.github\release.yml').Contains('title: Nouveautés')) "les catégories des notes générées sont copiées dans l'appli"
    Verifier ((Texte $c '.github\ISSUE_TEMPLATE\bug.yml').Contains("Version d'Aria Essai")) "le formulaire de bug porte le nom de l'appli"
    Verifier ((Texte $c '.github\ISSUE_TEMPLATE\config.yml').Contains('ZedjeK/Aria-Essai/security/advisories/new')) "les issues renvoient au signalement privé de l'appli"
    Verifier (Test-Path (Join-Path $c 'Aria-Essai.txt')) "un fichier nommé Aria-Modele est renommé"
    Verifier ((Texte $c 'Aria-Essai.txt').Contains('Aria-Essai : Une appli pour essayer le modèle. Port 8123.')) "son contenu est rempli"
    $version = "$(& (Join-Path $c 'tools\version.ps1') | Select-Object -Last 1)".Trim()
    Verifier ($version -eq '1.2.3') "tools\version.ps1 est celui de la stack"

    # La chaîne de release, sans GitHub : build, puis zip et empreinte.
    & (Join-Path $c 'build.ps1') | Out-Null
    & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null
    $zip = Join-Path $c '.work\release\Aria-Essai-1.2.3.zip'
    Verifier (Test-Path $zip) "empaqueter.ps1 produit Aria-Essai-1.2.3.zip"
    if (Test-Path $zip) {
        $attendu = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant() + '  Aria-Essai-1.2.3.zip'
        Verifier ((Texte $c '.work\release\Aria-Essai-1.2.3.zip.sha256').Trim() -eq $attendu) "le fichier .sha256 porte l'empreinte du zip"
        $extrait = Join-Path $c '.work\extrait'
        Expand-Archive -LiteralPath $zip -DestinationPath $extrait
        $contenu = @(Get-ChildItem -LiteralPath (Join-Path $extrait 'Aria-Essai-1.2.3') -Name | Sort-Object)
        Verifier (($contenu -join ',') -eq 'Aria-Essai.txt,BUILDINFO.txt,fichiers.txt,LICENCES-TIERS.txt') "le zip contient l'exe, BUILDINFO.txt, fichiers.txt et LICENCES-TIERS.txt ($($contenu -join ','))"
        $liste = @(Get-Content -LiteralPath (Join-Path $extrait 'Aria-Essai-1.2.3\fichiers.txt') -Encoding UTF8)
        Verifier (($liste -join ',') -eq 'Aria-Essai.txt,BUILDINFO.txt,LICENCES-TIERS.txt') "fichiers.txt liste tout le zip, sauf lui-même ($($liste -join ','))"
    }

    # Une version d'essai (décision 0014) s'empaquette aussi ; un autre suffixe est refusé.
    $versionAppli = Join-Path $c 'tools\version.ps1'
    [IO.File]::WriteAllText($versionAppli, "'1.2.3-essai.1'`n")
    & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null
    Verifier (Test-Path (Join-Path $c '.work\release\Aria-Essai-1.2.3-essai.1.zip')) "empaqueter.ps1 produit Aria-Essai-1.2.3-essai.1.zip"
    [IO.File]::WriteAllText($versionAppli, "'1.2.3-beta.1'`n")
    $refuse = $false
    try { & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null } catch { $refuse = $true }
    Verifier $refuse "empaqueter.ps1 refuse la version 1.2.3-beta.1"

    # La vitrine voulue se lit dans la fiche, sans GitHub : description = promesse, site = dernière version, sujets du
    # socle puis ceux de la fiche. Un sujet invalide arrête le script.
    $vitrine = Join-Path $c 'tools\vitrine.ps1'
    $voulue = & $vitrine -Voulu -Depot 'ZedjeK/Aria-Essai'
    Verifier ($voulue.Description -eq 'Une appli pour essayer le modèle.') "vitrine.ps1 prend la promesse de la fiche pour description"
    Verifier ($voulue.Site -eq 'https://github.com/ZedjeK/Aria-Essai/releases/latest') "vitrine.ps1 vise la page de la dernière version"
    Verifier ((@($voulue.Sujets) -join ',') -eq 'windows,windows-11,rust,tauri,svelte,desktop-app') "vitrine.ps1 pose les sujets du socle quand la fiche n'en ajoute pas ($(@($voulue.Sujets) -join ','))"
    $ficheEssai = Join-Path $c 'docs\FICHE.md'
    $ficheOrigine = Texte $c 'docs\FICHE.md'
    $ligneSujets = [regex]::Match($ficheOrigine, '(?m)^\| Topics GitHub \|.*$').Value
    Verifier ($ligneSujets -ne '') "la fiche de l'appli créée a la ligne « Topics GitHub »"
    [IO.File]::WriteAllText($ficheEssai, $ficheOrigine.Replace($ligneSujets, '| Topics GitHub | `markdown` `windows` `editeur` |'))
    $voulue = & $vitrine -Voulu -Depot 'ZedjeK/Aria-Essai'
    Verifier ((@($voulue.Sujets) -join ',') -eq 'windows,windows-11,rust,tauri,svelte,desktop-app,markdown,editeur') "vitrine.ps1 ajoute les sujets de la fiche, sans doublon ($(@($voulue.Sujets) -join ','))"
    [IO.File]::WriteAllText($ficheEssai, $ficheOrigine.Replace($ligneSujets, '| Topics GitHub | `Mark Down` |'))
    $refuse = $false
    try { $null = & $vitrine -Voulu -Depot 'ZedjeK/Aria-Essai' } catch { $refuse = $true }
    Verifier $refuse "vitrine.ps1 refuse un sujet invalide"
    [IO.File]::WriteAllText($ficheEssai, $ficheOrigine)

    # Les accents de GitHub se lisent justes, même dans une console en page de codes 850 (issue #209) : un faux gh, en
    # tête du PATH, répond en UTF-8 comme le vrai.
    $fauxGh = Join-Path $c '.work\faux-gh'
    New-Item -ItemType Directory -Path $fauxGh -Force | Out-Null
    $utf8 = New-Object Text.UTF8Encoding $false
    $corps = '{"description":"Une appli pour essayer le modèle.","homepage":"https://github.com/ZedjeK/Aria-Essai/releases/latest","topics":[]}'
    [IO.File]::WriteAllText((Join-Path $fauxGh 'depot.json'), $corps, $utf8)
    [IO.File]::WriteAllText((Join-Path $fauxGh 'image.json'), '{"data":{"repository":{"usesCustomOpenGraphImage":true}}}', $utf8)
    [IO.File]::WriteAllText((Join-Path $fauxGh 'gh.cmd'), "@if `"%2`"==`"graphql`" (type `"%~dp0image.json`") else (type `"%~dp0depot.json`")`r`n", $utf8)
    $essai = "`$avant = [Console]::OutputEncoding; [Console]::OutputEncoding = [Text.Encoding]::GetEncoding(850)
        try { & '$vitrine' -Montrer -Depot 'ZedjeK/Aria-Essai'; if ([Console]::OutputEncoding.CodePage -ne 850) { throw 'encodage changé' } }
        finally { [Console]::OutputEncoding = `$avant }"
    $cheminOrigine = $env:PATH
    $env:PATH = "$fauxGh;$cheminOrigine"
    try { & $hote -NoProfile -ExecutionPolicy Bypass -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($essai))) | Out-Null }
    finally { $env:PATH = $cheminOrigine }
    Verifier ($LASTEXITCODE -eq 0) "vitrine.ps1 tourne dans une console en page de codes 850, et la lui rend"
    $avantEssai = @(Get-ChildItem -LiteralPath (Join-Path $c '.work') -Filter 'vitrine-avant-*.json')
    Verifier ($avantEssai.Count -eq 1) "vitrine.ps1 enregistre l'état d'avant"
    $descriptionLue = ([IO.File]::ReadAllText($avantEssai[0].FullName, $utf8) | ConvertFrom-Json).description
    Verifier ($descriptionLue -ceq 'Une appli pour essayer le modèle.') "vitrine.ps1 lit les accents de GitHub dans une console en page de codes 850 ($descriptionLue)"

    Write-Host "2. Un port déjà pris est refusé"
    $c = Nouvelle-Copie
    $code = Lancer-Init $c 8075
    Verifier ($code -ne 0) "init.ps1 s'arrête en erreur"
    Verifier (Test-Path (Join-Path $c 'stacks')) "rien n'a été modifié : stacks\ est toujours là"
    Verifier (Test-Path (Join-Path $c 'init.ps1')) "rien n'a été modifié : init.ps1 est toujours là"

    Write-Host "3. Un arbre de travail modifié est refusé"
    $c = Nouvelle-Copie
    Add-Content -LiteralPath (Join-Path $c 'CHANGELOG.md') -Value 'modification non validée'
    $code = Lancer-Init $c 8123
    Verifier ($code -ne 0) "init.ps1 s'arrête en erreur"
    Verifier (Test-Path (Join-Path $c 'stacks')) "rien n'a été modifié : stacks\ est toujours là"

    Write-Host "4. Une promesse qui casserait un tableau ou un script est refusée, une promesse longue passe"
    $c = Nouvelle-Copie
    $code = Lancer-Init $c 8123 'Une promesse | avec une barre verticale'
    Verifier ($code -ne 0) "init.ps1 s'arrête en erreur"
    Verifier (Test-Path (Join-Path $c 'stacks')) "rien n'a été modifié : stacks\ est toujours là"
    # La copie n'a pas bougé : on la réutilise pour une promesse qui casserait un fichier XML.
    $code = Lancer-Init $c 8123 'Rapide & sans souci'
    Verifier ($code -ne 0) "une esperluette est refusée"
    Verifier (Test-Path (Join-Path $c 'stacks')) "rien n'a été modifié : stacks\ est toujours là"
    # La plus longue promesse permise (200 caractères) : acceptée, et recopiée en entier.
    $longue = ('Une appli pour essayer le modèle. ' * 6).Substring(0, 199) + '.'
    $code = Lancer-Init $c 8123 $longue
    Verifier ($code -eq 0) "une promesse de $($longue.Length) caractères est acceptée"
    Verifier ((Texte $c 'README.md').Contains($longue)) "la promesse longue est recopiée en entier dans le README"
    # Dans le Rust des squelettes, la promesse dépasse vite la largeur que rustfmt accepte : la ligne qui la reçoit
    # doit suivre #[rustfmt::skip], sinon l'appli créée échoue à son premier contrôle de mise en forme (issue #57).
    Get-ChildItem -LiteralPath (Join-Path $racine 'stacks') -Recurse -File -Filter '*.rs' | ForEach-Object {
        $lignes = [IO.File]::ReadAllLines($_.FullName, [Text.Encoding]::UTF8)
        for ($i = 0; $i -lt $lignes.Count; $i++) {
            if ($lignes[$i].Contains('{{PROMESSE}}')) {
                $protegee = $i -gt 0 -and $lignes[$i - 1].Trim() -eq '#[rustfmt::skip]'
                Verifier $protegee "$($_.FullName.Substring($racine.Length + 1)):$($i + 1) : la promesse est sous #[rustfmt::skip]"
            }
        }
    }

    Write-Host "5. Un dossier qui contient une jonction est refusé"
    $c = Nouvelle-Copie
    $cible = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-cible-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Path $cible | Out-Null
    $copies.Add($cible)
    [IO.File]::WriteAllText((Join-Path $cible 'temoin.txt'), 'Aria-Modele')
    New-Item -ItemType Directory -Path (Join-Path $c '.work') | Out-Null
    New-Item -ItemType Junction -Path (Join-Path $c '.work\lien') -Target $cible | Out-Null
    $code = Lancer-Init $c 8123
    Verifier ($code -ne 0) "init.ps1 s'arrête en erreur"
    Verifier (Test-Path (Join-Path $c 'stacks')) "rien n'a été modifié : stacks\ est toujours là"
    Verifier ((Texte $cible 'temoin.txt') -ceq 'Aria-Modele') "la cible de la jonction est intacte"
    # La jonction est retirée avant le ménage, pour que la suppression de la copie ne la traverse pas.
    [IO.Directory]::Delete((Join-Path $c '.work\lien'))

    Write-Host "6. verifier-release.ps1 refuse une version incomplète"
    $c = Nouvelle-Copie
    $code = Lancer-Init $c 8123
    Verifier ($code -eq 0) "init.ps1 se termine sans erreur"
    $verif = Join-Path $c 'tools\verifier-release.ps1'
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -ne 0) "sans notes, avec fiche et licences à renseigner : refusé"
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -EssaiABlanc | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "l'essai à blanc liste les trous sans échouer"

    # On complète tout, comme avant une vraie version.
    $notes = (Texte $c '.github\release-notes.md').Replace('{VERSION}', '1.2.3').Replace('{REPO_URL}', 'https://github.com/ZedjeK/Aria-Essai')
    $notes = [regex]::Replace($notes, '(?s)<!--.*?-->\r?\n?', '')
    New-Item -ItemType Directory -Path (Join-Path $c 'docs\releases') -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $c 'docs\releases\v1.2.3.md'), $notes)
    [IO.File]::WriteAllText((Join-Path $c 'docs\FICHE.md'), (Texte $c 'docs\FICHE.md').Replace(': à renseigner', ': renseigné').Replace('| à renseigner', '| renseigné'))
    $licences = [regex]::Replace((Texte $c 'LICENCES-TIERS.txt'), '(?m)^\(à compléter.*\r?\n?', '').Replace('à renseigner', 'renseigné')
    [IO.File]::WriteAllText((Join-Path $c 'LICENCES-TIERS.txt'), $licences)
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 2>&1 | Out-String
    Verifier ($LASTEXITCODE -eq 0) "notes, fiche et licences complètes : accepté"
    Verifier ($sortie -match 'capture\.png manque') "sans capture du README : signalé, sans bloquer"

    # La vitrine se signale sans bloquer : mention « à partir de la version qui suivra », ligne trop longue, section
    # du squelette retirée.
    $readmeEssai = Join-Path $c 'README.md'
    $readmeOrigine = Texte $c 'README.md'
    $readmeAbime = $readmeOrigine.Replace('## Premiers pas', "À partir de la version qui suivra la 1.2.2 : $('x' * 130)`n`n## Pas à pas")
    [IO.File]::WriteAllText($readmeEssai, $readmeAbime)
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 2>&1 | Out-String
    Verifier ($LASTEXITCODE -eq 0) "une vitrine à revoir ne bloque pas la version"
    Verifier ($sortie -match 'version qui suivra') "la mention « à partir de la version qui suivra » est signalée"
    Verifier ($sortie -match 'plus de 120 caractères') "une ligne de plus de 120 caractères est signalée"
    Verifier ($sortie -match "sections du squelette : Premiers pas") "une section du squelette retirée est signalée"
    [IO.File]::WriteAllText($readmeEssai, $readmeOrigine)

    # Une version d'essai (vX.Y.Z-essai.N, décision 0014) a ses propres notes et le même contrôle ; un autre suffixe, ou
    # un numéro d'essai nul, n'est pas un tag de version.
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3-essai.1 | Out-Host
    Verifier ($LASTEXITCODE -ne 0) "une version d'essai sans notes : refusée"
    [IO.File]::WriteAllText((Join-Path $c 'docs\releases\v1.2.3-essai.1.md'), $notes)
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3-essai.1 | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "une version d'essai avec notes, fiche et licences complètes : acceptée"
    foreach ($tagRefuse in 'v1.2.3-essai.0', 'v1.2.3-essai.', 'v1.2.3-beta.1', 'v1.2-essai.1') {
        & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag $tagRefuse | Out-Host
        Verifier ($LASTEXITCODE -ne 0) "le tag $tagRefuse n'est pas un tag de version : refusé"
    }

    # Le version.ps1 de la stack rust-tauri lit une version d'essai, sur un Cargo.toml jetable (aucun build).
    $dossierVersion = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-version-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $copies.Add($dossierVersion)
    New-Item -ItemType Directory -Path (Join-Path $dossierVersion 'tools') -Force | Out-Null
    $scriptVersion = Join-Path $dossierVersion 'tools\version.ps1'
    Copy-Item -LiteralPath (Join-Path $racine 'stacks\rust-tauri\tools\version.ps1') -Destination $scriptVersion
    foreach ($cas in @(@('1.2.3', $true), @('1.2.3-essai.2', $true), @('1.2.3-essai.0', $false), @('1.2.3-beta.1', $false))) {
        [IO.File]::WriteAllText((Join-Path $dossierVersion 'Cargo.toml'), "[workspace.package]`nversion = `"$($cas[0])`"`n")
        if ($cas[1]) {
            $lue = "$(& $hote -NoProfile -ExecutionPolicy Bypass -File $scriptVersion | Select-Object -Last 1)".Trim()
            Verifier ($lue -eq $cas[0]) "version.ps1 de la stack rust-tauri lit $($cas[0])"
        }
        else {
            & $hote -NoProfile -ExecutionPolicy Bypass -File $scriptVersion | Out-Host
            Verifier ($LASTEXITCODE -ne 0) "version.ps1 de la stack rust-tauri refuse $($cas[0])"
        }
    }

    [IO.File]::WriteAllText((Join-Path $c 'docs\releases\v1.2.3.md'), $notes.Replace("Décompresse d'abord", 'Décompresse'))
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -ne 0) "des notes sans « décompresse d'abord » : refusé"

    # Avec un Cargo.lock, la liste des crates Rust de LICENCES-TIERS.txt doit porter son empreinte (fins de ligne LF).
    [IO.File]::WriteAllText((Join-Path $c 'docs\releases\v1.2.3.md'), $notes)
    $verrou = Join-Path $c 'Cargo.lock'
    [IO.File]::WriteAllText($verrou, "# essai`r`nversion = 4`r`n")
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -ne 0) "un Cargo.lock sans liste des crates Rust : refusé"
    $sha = [Security.Cryptography.SHA256]::Create()
    $empreinte = -join ($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes("# essai`nversion = 4`n")) | ForEach-Object { $_.ToString('x2') })
    $sha.Dispose()
    $licencesRust = Join-Path $c 'LICENCES-TIERS.txt'
    $avantRust = Texte $c 'LICENCES-TIERS.txt'
    [IO.File]::WriteAllText($licencesRust, $avantRust + "`r`nCargo.lock (SHA-256, fins de ligne LF) : $empreinte`r`n")
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "une liste qui porte l'empreinte de Cargo.lock : accepté"
    [IO.File]::WriteAllText($verrou, "# essai`nversion = 4`n")
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "la même empreinte avec des fins de ligne LF : accepté"
    [IO.File]::WriteAllText($verrou, "# essai`nversion = 4`n[[package]]`n")
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -ne 0) "un Cargo.lock modifié après la liste : refusé"

    Write-Host "7. Les actions des blocs de stack gardent le SHA des workflows"
    # Dependabot ne lit que .github\workflows : un SHA recopié dans un bloc d'outils resterait en arrière.
    $motif = 'uses:\s*([^\s@]+)@([0-9a-f]{40})'
    $epingles = @{}
    Get-ChildItem -LiteralPath (Join-Path $racine '.github\workflows') -Filter '*.yml' | ForEach-Object {
        foreach ($m in [regex]::Matches([IO.File]::ReadAllText($_.FullName), $motif)) {
            $action = $m.Groups[1].Value
            if (-not $epingles.ContainsKey($action)) { $epingles[$action] = New-Object Collections.Generic.List[string] }
            if (-not $epingles[$action].Contains($m.Groups[2].Value)) { $epingles[$action].Add($m.Groups[2].Value) }
        }
    }
    $doubles = @($epingles.Keys | Where-Object { $epingles[$_].Count -gt 1 })
    Verifier ($doubles.Count -eq 0) "chaque action a un seul SHA dans les workflows ($($doubles -join ', '))"
    $fragments = @(Get-ChildItem -LiteralPath (Join-Path $racine 'stacks') -Recurse -File -Filter 'outils*.txt' |
        Where-Object { $_.Directory.Name -eq '_socle' })
    foreach ($f in $fragments) {
        $relatif = $f.FullName.Substring($racine.Length + 1)
        foreach ($m in [regex]::Matches([IO.File]::ReadAllText($f.FullName), $motif)) {
            $action = $m.Groups[1].Value
            $sha = $m.Groups[2].Value
            Verifier ($epingles.ContainsKey($action) -and $epingles[$action].Contains($sha)) "${relatif} : $action garde le SHA des workflows"
        }
    }

    # Node.js : setup-node lit la version exacte dans le .node-version de la stack, jamais une version écrite en dur.
    $setupNode = @($fragments) + @(Get-ChildItem -LiteralPath (Join-Path $racine '.github\workflows') -Filter '*.yml')
    foreach ($f in $setupNode) {
        $texte = [IO.File]::ReadAllText($f.FullName)
        if ($texte -notmatch 'actions/setup-node@') { continue }
        $relatif = $f.FullName.Substring($racine.Length + 1)
        Verifier ($texte -notmatch '(?m)^\s*node-version\s*:') "${relatif} : setup-node lit un fichier de version, pas une version écrite en dur"
        Verifier ($texte -match '(?m)^\s*node-version-file\s*:') "${relatif} : setup-node a son node-version-file"
    }
    foreach ($f in $fragments) {
        $versionNode = Join-Path $f.Directory.Parent.FullName '.node-version'
        if ([IO.File]::ReadAllText($f.FullName) -notmatch 'actions/setup-node@') { continue }
        $ok = (Test-Path -LiteralPath $versionNode) -and ([IO.File]::ReadAllText($versionNode).Trim() -match '\A\d+\.\d+\.\d+\z')
        Verifier $ok "$($f.Directory.Parent.Name) : .node-version donne une version exacte (X.Y.Z)"
    }

    # Une release part d'un état propre : ni action de cache, ni cache que setup-node activerait de lui-même.
    $actionCache = 'uses:\s*(actions/cache|Swatinem/rust-cache)[@/]'
    $deRelease = @($fragments | Where-Object Name -eq 'outils-release.txt' | ForEach-Object FullName) +
        @('release.yml', 'socle-release.yml' | ForEach-Object { Join-Path $racine ".github\workflows\$_" })
    foreach ($chemin in $deRelease) {
        $texte = [IO.File]::ReadAllText($chemin)
        $relatif = $chemin.Substring($racine.Length + 1)
        Verifier ($texte -notmatch $actionCache -and $texte -notmatch '(?m)^\s*cache\s*:') "${relatif} : la release ne restaure aucun cache"
        $poses = [regex]::Matches($texte, 'uses:\s*actions/setup-node@').Count
        $coupes = [regex]::Matches($texte, '(?m)^\s*package-manager-cache\s*:\s*false\s*$').Count
        Verifier ($coupes -ge $poses) "${relatif} : setup-node a package-manager-cache: false"
    }
    $release = Texte $racine '.github\workflows\release.yml'
    Verifier ($release.Contains('# <<STACK:outils-release>>') -and -not $release.Contains('<<STACK:outils>>')) "release.yml prend les outils de release de la stack"
    # Les deux blocs d'une stack installent les mêmes outils aux mêmes versions : seul le cache les sépare.
    foreach ($f in @($fragments | Where-Object Name -eq 'outils.txt')) {
        $stack = $f.Directory.Parent.Name
        $blocRelease = Join-Path $f.Directory.FullName 'outils-release.txt'
        $existe = Test-Path -LiteralPath $blocRelease
        Verifier $existe "$stack : outils-release.txt donne ses outils à la release"
        if (-not $existe) { continue }
        $installe = @($f.FullName, $blocRelease | ForEach-Object {
                @([IO.File]::ReadAllLines($_) | Where-Object { $_ -match '^\s*(-\s+)?(uses|run|tool|node-version-file)\s*:' -and $_ -notmatch $actionCache } |
                    ForEach-Object { $_.Trim() }) -join "`n"
            })
        Verifier ($installe[0] -ceq $installe[1]) "$stack : outils.txt et outils-release.txt installent les mêmes outils"
    }

    Write-Host "8. Chaque script PowerShell du dépôt se lit sans erreur de syntaxe"
    # Certains scripts ne tournent pas en CI (proteger-depot.ps1 écrit sur GitHub) : leur syntaxe, au moins, est relue.
    $scripts = @(Get-ChildItem -LiteralPath $racine -Recurse -File -Filter '*.ps1' |
        Where-Object { $_.FullName -notmatch '[\\/]\.(git|work)[\\/]' })
    foreach ($s in $scripts) {
        $jetons = $null
        $erreurs = $null
        [Management.Automation.Language.Parser]::ParseFile($s.FullName, [ref]$jetons, [ref]$erreurs) | Out-Null
        $detail = ''
        if ($erreurs.Count -gt 0) { $detail = " (ligne $($erreurs[0].Extent.StartLineNumber) : $($erreurs[0].Message))" }
        Verifier ($erreurs.Count -eq 0) "$($s.FullName.Substring($racine.Length + 1)) se lit sans erreur de syntaxe$detail"
    }

    Write-Host "9. Le socle commun : une appli fraîchement créée est à jour, une appli modifiée ne l'est pas"
    $socle = @([IO.File]::ReadAllLines((Join-Path $racine 'tools\socle.txt'), [Text.Encoding]::UTF8) |
        ForEach-Object { $_.Trim() } | Where-Object { $_ -and -not $_.StartsWith('#') })
    Verifier ($socle.Count -gt 0) "tools\socle.txt liste des fichiers"
    foreach ($f in $socle) {
        $relatif = $f -replace '/', '\'
        $existe = Test-Path -LiteralPath (Join-Path $racine $relatif) -PathType Leaf
        Verifier $existe "$f existe dans le modèle"
        # Tout ce que init.ps1 réécrit : marqueur, bloc de stack, bloc retiré, ou le nom du modèle lui-même. Un
        # fichier qui en porte ne peut pas rester identique au modèle.
        if ($existe) {
            Verifier ((Texte $racine $relatif) -notmatch '\{\{[A-Z_]+\}\}|<<STACK:[a-z-]+>>|<!-- [A-Z]+:(debut|fin) -->|Aria-Modele') "$f ne porte rien que init.ps1 réécrit"
        }
    }
    $c = Nouvelle-Copie
    $code = Lancer-Init $c 8123
    Verifier ($code -eq 0) "init.ps1 se termine sans erreur"
    $verif = Join-Path $c 'tools\verifier-socle.ps1'
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Modele $racine | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "une appli fraîchement créée a tout le socle du modèle"
    [IO.File]::AppendAllText((Join-Path $c '.github\release.yml'), "`n# une ligne ajoutée dans l'appli`n")
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Modele $racine | Out-Host
    Verifier ($LASTEXITCODE -eq 1) "un fichier du socle modifié dans l'appli est signalé"
    Remove-Item -LiteralPath (Join-Path $c '.github\release.yml') -Force
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Modele $racine | Out-Host
    Verifier ($LASTEXITCODE -eq 1) "un fichier du socle absent de l'appli est signalé"

    Write-Host "10. nettoyer.ps1 ne supprime que ce qui se reconstruit"
    # Un faux dépôt dans un dossier jetable : tout ce que le script doit supprimer, et tout ce qu'il doit garder.
    $jetable = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-nettoyer-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $copies.Add($jetable)
    $depot = Join-Path $jetable 'Aria-Essai'
    $creer = {
        param([string]$relatif, [string]$texte = 'x')
        $chemin = Join-Path $depot $relatif
        New-Item -ItemType Directory -Path (Split-Path -Parent $chemin) -Force | Out-Null
        [IO.File]::WriteAllText($chemin, $texte)
    }
    & $creer '.git\HEAD' 'ref: refs/heads/main'
    & $creer 'target\CACHEDIR.TAG' 'Signature: 8a477f597d28d172789f06886806bc55'
    & $creer 'target\release\gros.bin' ('x' * 4096)
    & $creer 'socle\coeur\target\CACHEDIR.TAG'
    & $creer '.work\sortie\Aria-Essai.exe'
    & $creer 'interface\dist\index.html'
    & $creer '.work\protection-avant-2026-12-10T08-00-00.json' '{}'
    & $creer 'autre\target\a-garder.txt'
    & $creer 'interface\node_modules\paquet\target\CACHEDIR.TAG'
    & $creer 'src\main.rs' 'fn main() {}'
    New-Item -ItemType Directory -Path (Join-Path $depot 'tools') -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $racine 'tools\nettoyer.ps1') -Destination (Join-Path $depot 'tools')
    # Une jonction à la place de .work\release, vers un dossier hors du dépôt : ni suivie ni supprimée.
    $dehors = Join-Path $jetable 'dehors'
    New-Item -ItemType Directory -Path $dehors -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $dehors 'precieux.txt'), 'à garder')
    $null = & cmd.exe /c mklink /J (Join-Path $depot '.work\release') $dehors 2>&1
    $nettoyer = Join-Path $depot 'tools\nettoyer.ps1'
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $nettoyer -Montrer 2>&1 | Out-String
    Verifier ($LASTEXITCODE -eq 0 -and (Test-Path (Join-Path $depot 'target\release\gros.bin'))) "l'essai à blanc ne supprime rien"
    Verifier ($sortie -match 'Place gagnée') "l'essai à blanc dit la place gagnée"
    & $hote -NoProfile -ExecutionPolicy Bypass -File $nettoyer -SansDemander | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "nettoyer.ps1 se termine sans erreur"
    foreach ($parti in 'target', 'socle\coeur\target', '.work\sortie', 'interface\dist') {
        Verifier (-not (Test-Path -LiteralPath (Join-Path $depot $parti))) "$parti est supprimé"
    }
    foreach ($reste in '.work\protection-avant-2026-12-10T08-00-00.json', 'autre\target\a-garder.txt', 'interface\node_modules\paquet\target\CACHEDIR.TAG', 'src\main.rs', '.git\HEAD') {
        Verifier (Test-Path -LiteralPath (Join-Path $depot $reste)) "$reste est gardé"
    }
    Verifier (Test-Path -LiteralPath (Join-Path $dehors 'precieux.txt')) "une jonction n'est ni suivie ni vidée"
    # -Dossier : chaque dépôt Aria-* du dossier.
    & $creer 'target\CACHEDIR.TAG'
    & $hote -NoProfile -ExecutionPolicy Bypass -File $nettoyer -Dossier $jetable -SansDemander | Out-Host
    Verifier (-not (Test-Path -LiteralPath (Join-Path $depot 'target'))) "-Dossier nettoie les dépôts Aria-* du dossier"
    # La jonction se retire avant le ménage du dossier jetable, pour que rien ne la suive.
    $jonction = Join-Path $depot '.work\release'
    if (Test-Path -LiteralPath $jonction) { [IO.Directory]::Delete($jonction) }
    Write-Host "`n10. publier.ps1 ne publie jamais sur une simple touche Entrée"
    $publier = Join-Path $racine 'tools\publier.ps1'
    $arbre = [Management.Automation.Language.Parser]::ParseFile($publier, [ref]$null, [ref]$null)
    $confirmer = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Confirmer-Version' }, $true)
    . ([scriptblock]::Create($confirmer.Extent.Text))
    $Version = '1.4.0'
    $saisies = @{ '' = $false; 'o' = $false; 'oui' = $false; '1.4.1' = $false; ' 1.4.0 ' = $true }
    foreach ($saisie in $saisies.Keys) {
        $ConfirmPreference = 'High'
        Set-Item -Path function:Read-Host -Value { return $saisie }
        Verifier ((Confirmer-Version 'Essai') -eq $saisies[$saisie]) "la saisie « $saisie » $(if ($saisies[$saisie]) { 'confirme' } else { 'annule' })"
    }
    Set-Item -Path function:Read-Host -Value { throw 'non interactif' }
    $refus = $false
    try { $null = Confirmer-Version 'Essai' } catch { $refus = $_.Exception.Message -like '*-Oui*' }
    Verifier $refus 'sans console, la confirmation échoue et cite -Oui'
    $ConfirmPreference = 'None'
    Verifier (Confirmer-Version 'Essai') '-Oui passe la question'
    $texte = [IO.File]::ReadAllText($publier)
    Verifier ($texte -notmatch "ConfirmImpact") 'aucune confirmation de PowerShell, dont le choix par défaut est « Oui »'
    Verifier (([regex]::Matches($texte, 'Confirmer-Version "')).Count -eq 2) 'le tag et la publication la demandent'

    Write-Host "`n11. preparer-version.ps1 prépare une version"
    $c = Nouvelle-Copie
    $preparer = Join-Path $c 'tools\preparer-version.ps1'
    & $hote -NoProfile -ExecutionPolicy Bypass -File $preparer -Version 99.0.0 -Montrer | Out-Host
    Verifier ($LASTEXITCODE -eq 0 -and -not (git -C $c status --porcelain)) "-Montrer n'écrit rien"
    & $hote -NoProfile -ExecutionPolicy Bypass -File $preparer -Version 99.0.0 | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "modèle : la préparation se termine sans erreur"
    $changes = @(git -C $c status --porcelain | ForEach-Object { $_.Substring(3) } | Sort-Object)
    $attendus = @('docs/MODELE-JOURNAL.md', 'socle/coeur/Cargo.lock', 'socle/coeur/Cargo.toml', 'socle/interface/package-lock.json',
        'socle/interface/package.json', 'stacks/rust-tauri/Cargo.lock', 'stacks/rust-tauri/interface/package-lock.json') | Sort-Object
    Verifier (($changes -join ' ') -eq ($attendus -join ' ')) "modèle : les fichiers de version, et eux seuls ($($changes -join ', '))"
    Verifier ((Texte $c 'docs\MODELE-JOURNAL.md') -match '(?m)^## v99\.0\.0\r?$') "modèle : le journal a sa section"
    & $hote -NoProfile -ExecutionPolicy Bypass -File $preparer -Version 99.0.1 | Out-Host
    Verifier ($LASTEXITCODE -ne 0) "un dépôt aux modifications en cours est refusé"

    # Une appli réduite à ce que le script lit, avec la version.ps1 de la stack rust-tauri.
    $a = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-appli-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $copies.Add($a)
    foreach ($d in 'tools', '.github') { New-Item -ItemType Directory -Path (Join-Path $a $d) -Force | Out-Null }
    Copy-Item -LiteralPath (Join-Path $racine 'tools\preparer-version.ps1'), (Join-Path $racine 'tools\verifier-release.ps1'), (Join-Path $racine 'stacks\rust-tauri\tools\version.ps1') -Destination (Join-Path $a 'tools')
    Copy-Item -LiteralPath (Join-Path $racine '.github\release-notes.md') -Destination (Join-Path $a '.github')
    [IO.File]::WriteAllText((Join-Path $a 'Cargo.toml'), "[workspace.package]`nedition = `"2024`"`nversion = `"0.1.0`"`n")
    [IO.File]::WriteAllText((Join-Path $a 'Cargo.lock'), "version = 4`n`n[[package]]`nname = `"aria-appli`"`nversion = `"0.1.0`"`n`n[[package]]`nname = `"autre`"`nversion = `"0.1.0`"`nsource = `"registry`"`n")
    [IO.File]::WriteAllText((Join-Path $a 'CHANGELOG.md'), "# Journal`n`n## Non publié`n`n### Ajouté`n`n- Une nouveauté accentuée.`n")
    git -C $a init --quiet
    git -C $a add -A
    git -C $a -c user.name=essai -c user.email=essai@example.invalid -c commit.gpgsign=false commit --quiet -m essai
    & $hote -NoProfile -ExecutionPolicy Bypass -File (Join-Path $a 'tools\preparer-version.ps1') -Version 0.2.0 | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "appli : la préparation se termine sans erreur"
    $verrou = Texte $a 'Cargo.lock'
    Verifier ((Texte $a 'Cargo.toml') -match 'version = "0\.2\.0"') "appli : Cargo.toml porte la version"
    Verifier ($verrou -match 'name = "aria-appli"\nversion = "0\.2\.0"' -and $verrou -match 'name = "autre"\nversion = "0\.1\.0"') "appli : seules les crates de l'appli changent dans Cargo.lock"
    Verifier ((Texte $a 'CHANGELOG.md') -match '(?s)## Non publié\s+## 0\.2\.0\s+### Ajouté') "appli : « Non publié » devient la version"
    $notes = Texte $a 'docs\releases\v0.2.0.md'
    Verifier ($notes.Contains('- Une nouveauté accentuée.') -and -not $notes.Contains('{VERSION}')) "appli : les notes reprennent le CHANGELOG"
    Verifier ($notes.Contains('<!--')) "appli : le commentaire du modèle reste, la relecture est exigée"

    Write-Host "`n12. publier.ps1 contrôle le contenu du zip"
    $fonction = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Verifier-Zip' }, $true)
    function Verifier-Publier([bool]$condition, [string]$quoi) { if (-not $condition) { throw "Arrêt : $quoi" } }
    $controle = $fonction.Extent.Text -replace '(?m)^(\s*)Verifier ', '$1Verifier-Publier '
    . ([scriptblock]::Create($controle))
    # Un cas : son nom, ce que dit fichiers.txt, s'il doit être accepté, les fichiers rangés en plus dans le dossier du
    # zip (chemins relatifs), et ce que l'appli en déclare.
    $cas = @(
        @{ Nom = 'complet'; Liste = @('Aria-Essai.exe'); Ok = $true; EnPlus = @(); Declare = @() },
        @{ Nom = 'manquant'; Liste = @('Aria-Essai.exe', 'absent.dll'); Ok = $false; EnPlus = @(); Declare = @() },
        @{ Nom = 'en-trop'; Liste = @(); Ok = $false; EnPlus = @(); Declare = @() },
        @{ Nom = 'declare'; Liste = @('Aria-Essai.exe'); Ok = $true; EnPlus = @('app/__init__.py'); Declare = @('app/__init__.py') },
        @{ Nom = 'non-declare'; Liste = @('Aria-Essai.exe'); Ok = $false; EnPlus = @('app/__init__.py'); Declare = @() },
        @{ Nom = 'autre-chemin'; Liste = @('Aria-Essai.exe'); Ok = $false; EnPlus = @('app/__init__.py', 'app/autre.py'); Declare = @('app/__init__.py') }
    )
    foreach ($c in $cas) {
        $dossierZip = Join-Path $a "zip-$($c.Nom)\Aria-Essai-1.0.0"
        New-Item -ItemType Directory -Path $dossierZip -Force | Out-Null
        [IO.File]::WriteAllText((Join-Path $dossierZip 'Aria-Essai.exe'), 'faux')
        [IO.File]::WriteAllLines((Join-Path $dossierZip 'fichiers.txt'), [string[]]$c.Liste)
        foreach ($relatif in $c.EnPlus) {
            $cible = Join-Path $dossierZip $relatif
            New-Item -ItemType Directory -Path (Split-Path -Parent $cible) -Force | Out-Null
            [IO.File]::WriteAllText($cible, 'en plus')
        }
        $zip = Join-Path $a "$($c.Nom).zip"
        Compress-Archive -LiteralPath $dossierZip -DestinationPath $zip
        $accepte = $true
        # Comme sous « publier.ps1 -Publier -WhatIf », qui doit contrôler autant.
        $WhatIfPreference = $true
        try { $null = Verifier-Zip $zip (Join-Path $a "contenu-$($c.Nom)") ([string[]]$c.Declare) } catch { $accepte = $false; Write-Host "  $($_.Exception.Message)" }
        $WhatIfPreference = $false
        Verifier ($accepte -eq $c.Ok) "zip $($c.Nom) : $(if ($c.Ok) { 'accepté' } else { 'refusé' })"
        if ($c.Nom -eq 'declare') {
            Verifier (-not (Test-Path -LiteralPath (Join-Path $a 'contenu-declare\__init__.py'))) 'zip declare : le fichier déclaré en plus n''est pas extrait'
        }
    }

    # Le fichier tools\zip-en-plus.txt : des chemins simples, des commentaires, rien d'autre.
    $lecture = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Lire-ZipEnPlus' }, $true)
    . ([scriptblock]::Create($lecture.Extent.Text))
    $fichierEnPlus = Join-Path $a 'zip-en-plus.txt'
    Verifier (@(Lire-ZipEnPlus (Join-Path $a 'absent.txt')).Count -eq 0) 'zip-en-plus.txt absent : aucun chemin déclaré'
    [IO.File]::WriteAllLines($fichierEnPlus, [string[]]@('# le témoin de la version précédente', '', 'app\__init__.py ', 'LISEZMOI.txt'))
    $lus = @(Lire-ZipEnPlus $fichierEnPlus)
    Verifier ($lus.Count -eq 2 -and $lus[0] -ceq 'app/__init__.py' -and $lus[1] -ceq 'LISEZMOI.txt') 'zip-en-plus.txt : commentaires et lignes vides ignorés, chemins écrits avec des /'
    foreach ($mauvais in '../hors.txt', 'C:/Windows/x.dll', '/racine.txt', 'app/./x.py', 'app/*.py', 'fichiers.txt') {
        [IO.File]::WriteAllLines($fichierEnPlus, [string[]]@($mauvais))
        $refuse = $false
        try { $null = Lire-ZipEnPlus $fichierEnPlus } catch { $refuse = $true }
        Verifier $refuse "zip-en-plus.txt : « $mauvais » est refusé"
    }
}
finally {
    foreach ($copie in $copies) {
        # Seulement les dossiers jetables créés par ce script.
        if ($copie -like '*aria-modele-essai-*' -and (Test-Path -LiteralPath $copie)) {
            Remove-Item -LiteralPath $copie -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

Write-Host ""
if ($echecs.Count -gt 0) {
    Write-Host "$($echecs.Count) contrôle(s) manqué(s)." -ForegroundColor Red
    exit 1
}
Write-Host "Tous les contrôles passent." -ForegroundColor Cyan
exit 0
