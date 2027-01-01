# Selección de canciones

![Selección de canciones con las portadas en el centro, los grupos arriba a la izquierda y la búsqueda arriba a la derecha](pictures/song-selection.jpg)

1. **Grupos** de canciones. Cambia de grupo con `↑` y `↓`. Mantén pulsada la tecla para ir más rápido.
2. **Buscar.** Basta con escribir, sin hacer clic.
3. **Orden** de las canciones del grupo. Cámbialo con `F6`.
4. **La canción seleccionada.** `Intro` la inicia, `F3` la marca como favorita y `F5` la añade a una
   [playlist](playlists.md).
5. **Datos de la canción.** Aquí ves el año, el idioma, los géneros y la duración. Si ya se ha
   cantado, a la derecha verás el récord, quién lo tiene y el mejor resultado del primer
   cantante. Puedes mostrar [otros resultados](settings.md#mejores-resultados-de-una-canción) en ese
   espacio. Haz clic en ellos para abrir [la clasificación](#la-clasificación).
6. **Dificultad** de la canción en una escala de una a cinco marcas. El juego la estima
   según la extensión vocal, el número de tonos distintos, los saltos entre notas y la
   velocidad. En el rap solo cuenta la velocidad. Puedes
   [ocultarla](settings.md#mostrar-la-dificultad) en los ajustes.

## Explorar

- Recorre las portadas con `←` y `→`. Mantén pulsada la tecla para ir más rápido.
- `Mayús+←` y `Mayús+→` saltan a la inicial anterior o siguiente, e `Inicio` y `Fin` a la
  primera o la última canción. `Mayús+↑` y `Mayús+↓` saltan de inicial en inicial entre
  los grupos, algo muy útil si agrupas por artista.
- `Tab` elige una canción del grupo al azar. No se repite ninguna hasta que hayan salido
  todas. `Mayús+Tab` elige una de entre todos los grupos.
- Si te quedas en una canción suena una vista previa. `RePág` y `AvPág` ajustan el volumen.
- Con [Reproducción aleatoria](settings.md#reproducción-aleatoria), la selección de canciones avanza sola.
- Con `F2` cantas un [medley de 5 canciones aleatorias](medley.md#desde-la-selección-de-canciones) del grupo o de la búsqueda.
- `F7` solo [reproduce canciones](#reproducir-sin-cantar), sin cantar.
- En [Karaoke](karaoke.md) eliges las canciones de la misma forma. Allí no hay resultados ni medleys.
- Un símbolo con dos personas en la portada identifica un [dueto](duets.md). Verás el
  récord de cada voz.
- `Ctrl+R` [vuelve a leer las canciones](songs.md#canciones-nuevas). En Mac también sirve `Cmd+R`.

## Buscar

Escribe lo que sepas de la canción. La búsqueda abarca todos los grupos. Puedes combinar
palabras en cualquier orden y cada una puede referirse a algo distinto.

| Escribe | Qué encuentra |
|---|---|
| `queen 1984` | un artista y un año |
| `deutsch 80er rock` | un idioma, una década y un género |
| `pop 1990-1999` | un género y un intervalo de años |
| `christmas english` | una palabra del título, de una etiqueta o de la letra, y un idioma |

- Las **décadas** se pueden escribir como `80s`, `1980s` o `80er`.
- Puedes buscar los **idiomas** por su nombre en inglés, en alemán o en el propio idioma.
- También se busca en el título, el artista, la edición, las etiquetas y la letra. Los
  acentos, las mayúsculas y los apóstrofos no importan.
- Primero aparecen las canciones con tu texto en el título o el artista. Al final están
  las que solo lo tienen en la letra.
- Junto al texto verás el número de resultados. Las coincidencias se resaltan en color.
  La edición, la etiqueta o las palabras de la letra aparecen debajo de la portada.
- `Esc` borra la búsqueda.

En los ajustes puedes [excluir la letra de la búsqueda](settings.md#buscar-también-en-la-letra).

<!-- id: SongMenu -->
## Menú de la canción

`F8` abre un menú para la canción seleccionada. Solo muestra las opciones disponibles.
Muévete por ellas con `↑` y `↓` o con los botones superiores del mando. Pulsa `Intro`,
el botón de confirmación o `Start` para ejecutar la acción resaltada. Los atajos de teclado
que aparecen junto a las opciones también funcionan con el menú abierto.

![Menú con todas las acciones disponibles para la canción seleccionada](pictures/song-menu.jpg)

| Opción | Para qué sirve |
|---|---|
| **Cantar** | inicia la canción |
| **Cantar juntos** | elige a los cantantes para que compartan la puntuación media solo en esta canción, sin récords |
| **Medley con esta canción** | empieza una lista para un [medley](medley.md) con esta canción, como `F9` |
| **Medley de 5 canciones aleatorias** | empieza a cantar [cinco canciones del grupo](medley.md#desde-la-selección-de-canciones) de inmediato, como `F2` |
| **Medley de este grupo** | canta hasta 90 canciones del grupo al azar o, si es una playlist, en el orden de la lista |
| **Playlists** | muestra todas las [playlists](playlists.md), como `Mayús+F5` |
| **Añadir a favoritas** | marca la canción, como `F3` |
| **Clasificación** | muestra [quiénes han cantado la canción](#la-clasificación) |
| **Canción aleatoria de todos los grupos** | pasa a otra canción, como `Mayús+Tab` |
| **Reproducir sin cantar** | [reproduce canciones al azar](#reproducir-sin-cantar), como `F7` |
| **Volver a leer las canciones** | busca [canciones nuevas](songs.md#canciones-nuevas) en tus carpetas, como `Ctrl+R` (`Cmd+R` en Mac) |
| **Canción de un archivo MIDI** | abre el [conversor MIDI](editor.md#canciones-a-partir-de-archivos-midi) |
| **Comprobar archivo** | [busca errores](editor.md#comprobar-un-archivo-de-canción) en las notas |
| **Editar canción** | abre el [editor de canciones](editor.md), como `Ctrl+E` (`Cmd+E` en Mac) |

<!-- id: Ranking -->
## La clasificación

Aquí aparece una vez cada persona que ha cantado la canción, con su mejor resultado y la
fecha. Ábrela con un clic en los resultados junto a la canción o desde el menú de la canción.
Con `↑` y `↓` recorres la lista. Con `←` y `→` cambias de dificultad y, en un dueto, también
de voz. Al principio ves la dificultad del primer cantante.

<!-- id: Playback -->
## Reproducir sin cantar

`F7` reproduce la canción seleccionada de principio a fin y luego las demás del grupo en
orden aleatorio. Ninguna se repite hasta que hayan sonado todas. El vídeo ocupa toda la
pantalla. Si la canción no tiene vídeo, verás la portada. Se usa el volumen de la
[canción](settings.md#volumen-de-la-canción).

- `Tab` o `→` pasa a otra canción al azar.
- `RePág` y `AvPág` ajustan el volumen.
- `Intro` te permite cantar la canción que está sonando.
- `F7` o `Esc` vuelve a la selección de canciones.

Si hay vídeo, el nombre de la canción y las teclas desaparecen al cabo de unos segundos.
Mueve el ratón para volver a verlos.

## Grupos

Estos grupos aparecen primero. Los grupos vacíos se ocultan, al igual que **Nuevas**,
**Nunca cantadas** y **Duetos** si fueran a incluir todas las canciones. **Todas las canciones**
solo aparece si tu colección tiene más de un grupo.

| Grupo | Contenido |
|---|---|
| **Favoritas** | las canciones que has marcado |
| **Nuevas** | canciones cuyo archivo de texto ha cambiado en los últimos 30 días |
| **Nunca cantadas** | canciones que nadie ha cantado hasta el final |
| **Más cantadas** | tus 50 canciones más cantadas |
| **Duetos** | canciones a dos voces |
| **Todas las canciones** | toda la colección |

Después vienen tus [playlists](playlists.md) y los grupos de tu colección. Con `F4` cambias el criterio de agrupación.

| Agrupar por | De dónde sale el grupo |
|---|---|
| **Carpeta** | las carpetas de tu colección |
| **Género**, **Idioma**, **Edición** | los datos de la canción. Si tiene dos géneros, aparece en ambos grupos. |
| **Década** | el año de la canción |
| **Inicial** | la primera letra del nombre del artista |
| **Artista** | el artista. Cada uno tiene su propio grupo. |
| **Medley** | el origen del [fragmento para el medley](medley.md#los-fragmentos). Puede ser **Con marcas**, **Encontrado automáticamente** o **Sin parte para medley**. |

Las canciones sin ese dato se agrupan al final en **Desconocido**.

## Orden

`F6` ordena las canciones del grupo por artista, título, año, duración o mejor resultado,
o las coloca en orden aleatorio. **Más cantadas** y las playlists mantienen su propio orden.

## Editar una canción

`Ctrl+E` (`Cmd+E` en Mac) abre la canción seleccionada en el [editor de canciones](editor.md).
El atajo actual aparece al pie de la pantalla y en el menú de la canción. `Ctrl+M` abre el
[conversor MIDI](editor.md#canciones-a-partir-de-archivos-midi) también en Mac, ya que macOS se reserva `Cmd+M`.

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
