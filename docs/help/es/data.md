# Datos y opciones de inicio

## Dónde están los datos

Dracanto guarda todos sus datos en una carpeta.

| Sistema | Carpeta |
|---|---|
| macOS | `~/Library/Application Support/rsing/` |
| Windows | `%APPDATA%\rsing\` |
| Linux | `~/.config/rsing/` |

Todo se queda en tu ordenador. El juego no envía nada a internet. Solo descarga un archivo,
y únicamente si lo confirmas. Es el modelo para la [separación de voz](settings.md#separación-de-voz).

Si usas [móviles](open-mic.md), el juego abre una página en tu red local. Quien haya escaneado
el código puede ver la lista de canciones y los nombres y peticiones de los invitados, escuchar
las canciones y leer las letras.

| Archivo | Contenido |
|---|---|
| `settings.json` | Ajustes, favoritos, micrófonos elegidos y sus retardos. |
| `playlists.json` | Tus [playlists](playlists.md). |
| `statistics.sqlite3` | Perfiles, historial y récords. |
| `contests` | Partidas guardadas de Challenge, Liga, Equipos, Tres en raya y torneos. Cada una tiene su propio archivo. [Cómo continuar](party.md#continuar-más-tarde) |
| `statistics.before-….sqlite3` | Copia de las estadísticas previa a los cambios de una versión más reciente del juego. Puedes borrarla cuando todo funcione. |
| `statistics.before-delete.sqlite3` | Copia de las estadísticas anterior al [borrado de resultados](statistics.md#eliminar-resultados). |
| `song-files.json` | Canciones que contenían tus archivos la última vez que el juego los leyó. Así tus resultados siguen asociados a la canción aunque la cambies en otro programa. |
| `editor-shortcuts.json` | Teclas que has cambiado en el editor de canciones. |
| `phones` | Clave y certificado de la página de los [móviles](open-mic.md), lista de móviles que sirven de micrófono y [última velada](open-mic.md#continuar-otro-día) de Open Mic (`evening.json`). Si borras la carpeta con el juego cerrado, los códigos impresos dejan de funcionar. |
| `models` | Modelo para la [separación de voz](settings.md#separación-de-voz), de 84 MB, si lo has descargado. |
| `backing-cache` | Canciones sin voz creadas con la separación de voz, hasta 2 GiB. Cierra el juego antes de borrar la carpeta. El juego vuelve a crearlas. |
| `Themes` | Carpeta para tus propios [temas](themes.md). La creas tú. |
| `settings.json.bak` | Archivo de ajustes que no se pudo leer. El juego arrancó con los ajustes predeterminados. |
| `recovery` | Carpeta con los cambios sin guardar del editor de canciones. A partir de la segunda línea, cada archivo contiene una canción completa en formato de texto. Si borras la carpeta, pierdes esos cambios. |

Las [capturas de pantalla](camera-and-recording.md#capturas-de-pantalla), el registro de la sesión y
las [voces grabadas](camera-and-recording.md#grabar-las-voces) se guardan fuera de esta carpeta.
Normalmente están en carpetas llamadas `Dracanto` dentro de tus carpetas de imágenes y de música.

<!-- id: Portable -->
## Lleva el juego contigo

Dracanto puede guardarlo todo junto al programa, por ejemplo en una memoria USB.

1. Descomprime el juego en una carpeta donde puedas escribir. Evita `Program Files`.
2. Crea un archivo de texto vacío llamado `portable.txt` junto al programa. En un Mac,
   colócalo junto a `Dracanto.app`.
3. Inicia el juego.

Todo lo que figura en la tabla anterior estará en la carpeta `Data` junto al programa.
Salvo que elijas otra [carpeta de imágenes y registros](settings.md#carpeta-de-imágenes-y-registros),
las capturas, las grabaciones y el registro de la sesión también se guardarán allí.
La carpeta principal de canciones será `Songs`, junto al programa.

Si ya habías jugado en este ordenador, al iniciar el juego portátil por primera vez te preguntará
si quieres copiar los ajustes, perfiles y resultados. Los originales se quedan donde están.
Las canciones no se copian. Después, el juego se reinicia.

El juego vuelve a encontrar las [carpetas de canciones](settings.md#carpetas-de-canciones) de la misma
unidad aunque esta tenga otra letra o nombre en el siguiente ordenador.

Si el juego no puede escribir en su carpeta, te avisa y no se inicia. En ese caso, mueve la
carpeta del juego a otro sitio o borra `portable.txt`. La opción `--data` tiene prioridad sobre `portable.txt`.

**En Mac**, macOS puede ejecutar las aplicaciones descargadas de internet desde una ubicación
oculta hasta que las muevas. Si el juego no detecta `portable.txt`, usa el Finder para mover
`Dracanto.app` a otra carpeta y devolverlo a la original.

## Hacer una copia de seguridad

Cierra el juego y copia la carpeta completa que se indica [arriba](#dónde-están-los-datos) o la carpeta
`Data` si usas el [juego portátil](#lleva-el-juego-contigo). Esta copia no incluye tus canciones,
imágenes ni grabaciones. Para cambiar de ordenador, coloca la copia en el mismo sitio en el
nuevo ordenador.

## Opciones de inicio

Estas opciones cambian cómo se inicia el juego. No las necesitas para el uso habitual.
Escríbelas después del nombre del programa.

| Opción | Efecto |
|---|---|
| Una carpeta o `--songs FOLDER` | La primera carpeta es la principal de canciones. El juego también busca en las demás. |
| `--fullscreen`, `--windowed` | Inicia el juego a pantalla completa o en una ventana. |
| `--language CODE` | Elige el idioma para este inicio, por ejemplo `es` para español. |
| `--data FOLDER` | Cambia la ubicación de los ajustes, estadísticas, perfiles y temas. |
| `--help`, `--version` | Muestra las opciones o la versión. |

```sh
./dracanto --fullscreen --language es ~/Karaoke
```

El juego también busca en las carpetas del ajuste [Carpetas de canciones](settings.md#carpetas-de-canciones).

## Variables de entorno

Tienen prioridad sobre los ajustes. Las opciones de inicio tienen prioridad sobre las variables.

| Variable | Efecto |
|---|---|
| `RSING_SONGS` | Carpeta principal de canciones. |
| `RSING_THEMES` | Carpeta con tus propios temas. El juego deja de buscar en las demás ubicaciones. |
| `RSING_RECORDINGS` | Carpeta para las voces grabadas. |
| `RSING_FULLSCREEN` | Con `1` el juego se inicia a pantalla completa y con `0` en una ventana. |
| `RSING_VIDEO_HWACCEL` | `none` decodifica los vídeos sin la tarjeta gráfica. El valor habitual es `auto`. |
| `RSING_AUDIO_OUTPUT` | En Linux, nombre de la salida de audio. `default` usa la del sistema. |
| `RSING_MIC_FILTER` | En Linux, `0` muestra todos los dispositivos de entrada, incluso los que no suelen ser micrófonos. |
| `RSING_FRAME_STATS` | Con `1` se muestran en el terminal los tiempos por fotograma cada segundo. |

Con `RSING_VIDEO_HWACCEL` también puedes indicar los métodos que quieres probar, separados por comas.

| Sistema | Métodos |
|---|---|
| macOS | `videotoolbox` |
| Windows | `d3d11va`, `dxva2`, `qsv`, `cuda`, `vulkan` |
| Linux | `cuda`, `vaapi`, `vdpau`, `drm`, `vulkan` |
| NVIDIA Jetson | `jetson` |

Los paquetes de la página de descargas admiten `d3d11va` y `dxva2` en Windows y `cuda` (NVIDIA)
y `vulkan` en Linux. En un Jetson, todos los paquetes para ARM admiten `jetson`. Para usar los
demás métodos tienes que compilar el juego por tu cuenta.

Ejemplo para Linux

```sh
RSING_FULLSCREEN=1 RSING_SONGS=~/Karaoke ./dracanto
```

Ejemplo para Windows en el símbolo del sistema

```bat
set RSING_FULLSCREEN=1
Dracanto.exe
```

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
