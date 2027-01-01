# Canciones

Dracanto lee canciones en formato UltraStar, que usan muchos juegos de karaoke.
Cada canción consta de un archivo de texto con las notas y la letra y un archivo de música.

## La colección de canciones

La colección es una carpeta del disco. Su ubicación depende del sistema que uses.

| Sistema | Carpeta |
|---|---|
| macOS, si abres el juego desde el Finder | `Dracanto` en tu carpeta Música. El juego la crea la primera vez que lo abres |
| Windows, Linux | `Songs` en la carpeta desde la que inicias el juego o, si ahí no existe, `Songs` junto al programa |

Si el juego no encuentra canciones, en la selección de canciones verás en qué carpeta ha buscado.

## Canciones nuevas

Si añades canciones con el juego abierto, pulsa `Ctrl+R` (`Cmd+R` en Mac) en la selección de
canciones para que aparezcan. La opción **Volver a leer las canciones** del
[menú de la canción](song-selection.md#menú-de-la-canción) y de los ajustes hace lo mismo.
La lista actual sigue visible hasta que la nueva está lista. Tu canción sigue seleccionada
y la lista de un medley conserva sus canciones. Al terminar, el juego te dice cuántas
canciones hay y cuántas son nuevas.

Si no se puede leer una carpeta, por ejemplo porque el disco está desconectado, sus
canciones se mantienen en la lista y el juego indica de qué carpeta se trata. Si hay una
canción o una competición en curso, la lista nueva se aplica al terminar.

## Otra carpeta

También puedes dejar las canciones donde están. Abre **Ajustes → Selección de canciones →
Carpetas de canciones** y añade la carpeta que las contiene. Puedes añadir varias carpetas,
incluso de otros discos. El juego busca en ellas y en la carpeta principal y vuelve a leer
todas las canciones de inmediato.

También puedes indicar la carpeta principal al iniciar el juego.

- **Windows.** Arrastra la carpeta de tu colección sobre `Dracanto.exe`.
- **macOS y Linux.** Inicia el juego desde un terminal e indica la carpeta.

```sh
# macOS
RSING_SONGS=/path/to/songs open Dracanto.app

# Linux
./dracanto /path/to/songs
```

## La carpeta de una canción

Cada canción tiene su propia carpeta con estos archivos.

| Archivo | Contenido |
|---|---|
| `Artist - Title.txt` | notas y letra, obligatorio |
| `Artist - Title.mp3` | música, obligatorio. También puede ser OGG Vorbis, FLAC, WAV o M4A (AAC) |
| `Artist - Title.mp4` | vídeo, opcional |
| `cover.jpg` | portada, opcional |

- El archivo de texto indica los nombres de los archivos de música, vídeo, portada y
  fondo. No se distingue entre mayúsculas y minúsculas.
- El primer nivel de carpetas determina el grupo. Una canción en `Songs/Pop/Artist - Title`
  pertenece al grupo **Pop**. Las canciones que están directamente en la carpeta de la
  colección aparecen en **Sin categoría**. También puedes
  [agruparlas de otra forma](song-selection.md#grupos).
- Pon una canción en cada carpeta y, si la tienes, también su versión a dúo. Si hay varios
  archivos de texto del mismo tipo, el juego da preferencia al que se llama igual que la
  carpeta. Si no lo hay, elige el primero que funcione. Con
  [Todas las versiones de una canción](settings.md#todas-las-versiones-de-una-canción) las muestra todas.
- El juego nunca cambia tus archivos por su cuenta. Solo escribe en ellos el
  [editor de canciones](editor.md) cuando guardas los cambios.
- También puedes crear una canción [a partir de un archivo MIDI](editor.md#canciones-a-partir-de-archivos-midi).

## Dónde conseguir canciones

Tienes dos opciones seguras.

1. **Canciones que sus autores permiten usar.** En `performous.org/songs`, el proyecto
   Performous ofrece canciones con música y notas bajo licencias Creative Commons y
   similares. La mayoría solo son gratuitas para uso no comercial.
2. **Notas que escribas tú** para música que te pertenezca o que hayas creado.

La música y la letra pertenecen a sus autores. También podrías necesitar permiso para
cantar en público.

## Falta una canción

Una canción no aparece si hay un error en el archivo de texto o en el de música, o si
tiene más de dos voces. En **Ajustes → Selección de canciones → Canciones omitidas**
verás qué archivos faltan en la lista y por qué. Encontrarás más información en
[Solución de problemas](troubleshooting.md#falta-una-canción).

![Lista de canciones omitidas con el motivo de cada omisión](pictures/skipped-songs.jpg)

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
