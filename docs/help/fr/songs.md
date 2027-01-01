# Chansons

Dracanto lit les chansons au format UltraStar, utilisé par de nombreux jeux de karaoké.
Une chanson se compose d’un fichier texte avec les notes et les paroles et d’un fichier
de musique.

## La collection de chansons

Ta collection se trouve dans un dossier sur ton disque. Son emplacement dépend de ton système.

| Système | Dossier |
|---|---|
| macOS, si tu lances le jeu depuis le Finder | `Dracanto` dans ton dossier Musique. Le jeu le crée au premier démarrage |
| Windows, Linux | `Songs` dans le dossier depuis lequel tu lances le jeu ou, à défaut, `Songs` à côté du programme |

Si le jeu ne trouve aucune chanson, l’écran de choix des chansons indique dans quel dossier il a cherché.

## Nouvelles chansons

Si tu ajoutes des chansons pendant que le jeu est ouvert, appuie sur `Ctrl+R` (`Cmd+R` sur
Mac) dans le choix des chansons pour les faire apparaître. L’option **Relire les chansons**
du [menu de la chanson](song-selection.md#menu-de-la-chanson) et des paramètres a le même effet.
La liste actuelle reste affichée jusqu’à ce que la nouvelle soit prête. Ta chanson reste
sélectionnée et la liste d’un medley conserve ses chansons. Le jeu t’indique ensuite le
nombre total de chansons et combien sont nouvelles.

Si un dossier est illisible, par exemple parce que son disque est débranché, ses chansons
restent dans la liste et le jeu indique le nom du dossier. Si une chanson ou un concours
est en cours, la nouvelle liste attend la fin pour s’afficher.

## Un autre dossier

Tu peux aussi laisser tes chansons là où elles sont. Ouvre **Paramètres → Choix des chansons →
Dossiers de chansons** et ajoute leur dossier. Tu peux ajouter plusieurs dossiers, même sur
d’autres disques. Le jeu les parcourt en même temps que le dossier principal et relit aussitôt
toutes les chansons.

Tu peux aussi indiquer le dossier principal au démarrage du jeu.

- **Windows.** Fais glisser le dossier de ta collection sur `Dracanto.exe`.
- **macOS et Linux.** Lance le jeu dans un terminal en indiquant le dossier.

```sh
# macOS
RSING_SONGS=/path/to/songs open Dracanto.app

# Linux
./dracanto /path/to/songs
```

## Le dossier d’une chanson

Chaque chanson a son propre dossier qui contient les fichiers suivants.

| Fichier | Contenu |
|---|---|
| `Artist - Title.txt` | notes et paroles, obligatoire |
| `Artist - Title.mp3` | musique, obligatoire. Les formats OGG Vorbis, FLAC, WAV et M4A (AAC) conviennent aussi |
| `Artist - Title.mp4` | vidéo, facultative |
| `cover.jpg` | pochette, facultative |

- Le fichier texte indique les noms des fichiers de musique, de vidéo, de pochette et
  d’arrière-plan. Les majuscules et les minuscules n’ont pas d’importance.
- Le premier niveau de dossiers détermine le groupe. Une chanson dans `Songs/Pop/Artist - Title`
  fait partie du groupe **Pop**. Les chansons placées directement dans le dossier de la
  collection se trouvent dans **Sans catégorie**. Tu peux aussi
  [les grouper autrement](song-selection.md#groupes).
- Mets une chanson par dossier, avec sa version en duo si tu en as une. S’il y a plusieurs
  fichiers texte du même type, le jeu privilégie celui qui porte le nom du dossier ou, à
  défaut, le premier qui fonctionne. Avec
  [Toutes les versions d’une chanson](settings.md#toutes-les-versions-dune-chanson), il les affiche toutes.
- Le jeu ne modifie jamais tes fichiers de lui-même. Seul l’[éditeur de chansons](editor.md)
  y écrit, et uniquement quand tu enregistres.
- Tu peux aussi créer une chanson [à partir d’un fichier MIDI](editor.md#créer-des-chansons-à-partir-de-fichiers-midi).

## Où trouver des chansons

Voici deux façons sûres de te procurer des chansons.

1. **Des chansons dont les auteurs autorisent l’utilisation.** Sur `performous.org/songs`,
   le projet Performous propose des chansons avec musique et notes sous licence Creative
   Commons ou similaire. La plupart ne sont gratuites que pour un usage non commercial.
2. **Des notes que tu écris toi-même** pour de la musique qui t’appartient ou que tu as créée.

La musique et les paroles appartiennent à leurs auteurs. Chanter en public peut aussi
nécessiter une autorisation.

## Il manque une chanson

Une chanson n’apparaît pas si son fichier texte ou sa musique contient une erreur, ou si
elle a plus de deux voix. Dans **Paramètres → Choix des chansons → Chansons ignorées**,
tu trouveras le nom de chaque fichier absent de la liste et la raison de son absence.
Pour en savoir plus, consulte la page [Dépannage](troubleshooting.md#il-manque-une-chanson).

![Liste des chansons ignorées avec la raison indiquée pour chacune](pictures/skipped-songs.jpg)

---

*Cette page a été rédigée avec l’aide de l’IA. Voir [Créé avec l’IA](about.md#créé-avec-lia).*
