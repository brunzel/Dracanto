# Données et options de démarrage

## Où trouver les données

Dracanto conserve ses données dans un seul dossier.

| Système | Dossier |
|---|---|
| macOS | `~/Library/Application Support/rsing/` |
| Windows | `%APPDATA%\rsing\` |
| Linux | `~/.config/rsing/` |

Tout reste sur ton ordinateur. Le jeu n’envoie rien sur Internet. Il ne télécharge qu’un seul
fichier, après ta confirmation. C’est le modèle de [séparation du chant](settings.md#séparation-du-chant).

Si tu utilises des [téléphones](open-mic.md), le jeu ouvre une page sur ton réseau local. Toute
personne qui a scanné le code peut y voir la liste des chansons, les noms et les souhaits des
invités, écouter les chansons et lire leurs paroles.

| Fichier | Contenu |
|---|---|
| `settings.json` | Paramètres, favoris, microphones choisis et leurs retards. |
| `playlists.json` | Tes [playlists](playlists.md). |
| `statistics.sqlite3` | Profils, historique et records. |
| `contests` | Parties sauvegardées de Challenge, de Ligue, d’Équipes, de Morpion et de tournoi. Chacune a son propre fichier. [Comment reprendre une partie](party.md#reprendre-plus-tard) |
| `statistics.before-….sqlite3` | Copie des statistiques avant leur modification par une version plus récente du jeu. Tu peux la supprimer une fois que tout fonctionne. |
| `statistics.before-delete.sqlite3` | Copie des statistiques avant la [suppression de résultats](statistics.md#supprimer-des-résultats). |
| `song-files.json` | Chansons que contenaient tes fichiers la dernière fois que le jeu les a lus. Ainsi, tes résultats restent associés à la chanson même si tu la modifies dans un autre programme. |
| `editor-shortcuts.json` | Touches que tu as changées dans l’éditeur de chansons. |
| `phones` | Clé et certificat de la page des [téléphones](open-mic.md), liste des téléphones utilisés comme micros et [dernière soirée](open-mic.md#reprendre-un-autre-jour) Open Mic (`evening.json`). Si tu supprimes le dossier quand le jeu est fermé, les codes imprimés ne fonctionnent plus. |
| `models` | Modèle de [séparation du chant](settings.md#séparation-du-chant) de 84 Mo si tu l’as téléchargé. |
| `backing-cache` | Chansons sans voix créées par la séparation du chant, jusqu’à 2 Gio. Ferme le jeu avant de supprimer ce dossier. Le jeu recréera les accompagnements. |
| `Themes` | Dossier de tes [thèmes](themes.md) personnels. À toi de le créer. |
| `settings.json.bak` | Fichier de paramètres que le jeu n’a pas pu lire. Il a alors démarré avec les paramètres par défaut. |
| `recovery` | Dossier des modifications non enregistrées de l’éditeur de chansons. Chaque fichier contient, à partir de la deuxième ligne, un fichier de chanson complet. Si tu supprimes ce dossier, tu perds ces modifications. |

Les [captures d’écran](camera-and-recording.md#captures-décran), le journal de la session et
les [voix enregistrées](camera-and-recording.md#enregistrer-les-voix) se trouvent ailleurs. En général,
ils sont dans des dossiers nommés `Dracanto` parmi tes images et ta musique.

<!-- id: Portable -->
## Emporter le jeu

Dracanto peut tout conserver à côté du programme, par exemple sur une clé USB.

1. Décompresse le jeu dans un dossier où tu as le droit d’écrire. Évite `Program Files`.
2. Crée un fichier texte vide nommé `portable.txt` à côté du programme. Sur Mac, place-le
   à côté de `Dracanto.app`.
3. Lance le jeu.

Tout ce qui figure dans le tableau ci-dessus se trouve maintenant dans le dossier `Data` à côté
du programme. Sauf si tu choisis un autre [dossier pour les images et les journaux](settings.md#dossier-des-images-et-journaux),
les captures, les enregistrements et le journal de la session y vont aussi. Le dossier principal
de tes chansons est `Songs`, à côté du programme.

Si tu as déjà joué sur cet ordinateur, au premier démarrage le jeu te propose de copier
tes paramètres, tes profils et tes résultats. Les originaux restent en place. Les chansons
ne sont pas copiées. Le jeu redémarre ensuite.

Le jeu retrouve les [dossiers de chansons](settings.md#dossiers-de-chansons) sur le même support
même si sa lettre ou son nom change sur l’ordinateur suivant.

Si le jeu ne peut pas écrire dans son dossier, il te le signale et ne démarre pas. Déplace
alors le dossier du jeu ou supprime `portable.txt`. L’option `--data` a priorité sur `portable.txt`.

**Sur Mac**, macOS peut lancer une application téléchargée sur Internet depuis un emplacement
caché tant que tu ne l’as pas déplacée. Si le jeu ne détecte pas `portable.txt`, déplace
`Dracanto.app` dans un autre dossier avec le Finder, puis remets l’application à sa place.

## Faire une sauvegarde

Ferme le jeu et copie le dossier indiqué [plus haut](#où-trouver-les-données) en entier ou le dossier
`Data` si tu utilises le [jeu portable](#emporter-le-jeu). Cette copie ne sauvegarde pas
tes chansons, tes images ni tes enregistrements. Pour changer d’ordinateur, mets la copie au
même endroit sur le nouvel ordinateur.

## Options de démarrage

Ces options changent la façon dont le jeu démarre. Tu n’en as pas besoin en temps normal.
Écris-les après le nom du programme.

| Option | Effet |
|---|---|
| Un dossier ou `--songs FOLDER` | Le premier dossier est le dossier principal des chansons. Le jeu cherche aussi dans les autres. |
| `--fullscreen`, `--windowed` | Lance le jeu en plein écran ou dans une fenêtre. |
| `--language CODE` | Choisit la langue pour ce démarrage, par exemple `fr` pour le français. |
| `--data FOLDER` | Change l’emplacement des paramètres, statistiques, profils et thèmes. |
| `--help`, `--version` | Affiche les options ou la version. |

```sh
./dracanto --fullscreen --language fr ~/Karaoke
```

Le jeu cherche aussi dans les dossiers du paramètre [Dossiers de chansons](settings.md#dossiers-de-chansons).

## Variables d’environnement

Elles ont priorité sur les paramètres. Les options de démarrage ont priorité sur les variables.

| Variable | Effet |
|---|---|
| `RSING_SONGS` | Dossier principal des chansons. |
| `RSING_THEMES` | Dossier de tes thèmes personnels. Le jeu cesse de chercher aux autres emplacements. |
| `RSING_RECORDINGS` | Dossier des voix enregistrées. |
| `RSING_FULLSCREEN` | Avec `1`, le jeu démarre en plein écran et avec `0`, dans une fenêtre. |
| `RSING_VIDEO_HWACCEL` | `none` décode les vidéos sans la carte graphique. La valeur habituelle est `auto`. |
| `RSING_AUDIO_OUTPUT` | Sous Linux, nom de la sortie audio. `default` conserve celle du système. |
| `RSING_MIC_FILTER` | Sous Linux, `0` affiche tous les périphériques d’entrée, même ceux qui ne sont généralement pas des microphones. |
| `RSING_FRAME_STATS` | Avec `1`, le terminal affiche chaque seconde les temps de rendu des images. |

Tu peux aussi indiquer dans `RSING_VIDEO_HWACCEL` les méthodes à essayer, séparées par des virgules.

| Système | Méthodes |
|---|---|
| macOS | `videotoolbox` |
| Windows | `d3d11va`, `dxva2`, `qsv`, `cuda`, `vulkan` |
| Linux | `cuda`, `vaapi`, `vdpau`, `drm`, `vulkan` |
| NVIDIA Jetson | `jetson` |

Les versions proposées sur la page de téléchargement prennent en charge `d3d11va` et `dxva2`
sous Windows, et `cuda` (NVIDIA) et `vulkan` sous Linux. Sur Jetson, toutes les versions pour
ARM prennent en charge `jetson`. Pour les autres méthodes, il faut compiler le jeu toi-même.

Exemple pour Linux

```sh
RSING_FULLSCREEN=1 RSING_SONGS=~/Karaoke ./dracanto
```

Exemple pour Windows dans l’invite de commandes

```bat
set RSING_FULLSCREEN=1
Dracanto.exe
```

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
