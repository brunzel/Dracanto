# Estadísticas

En **Estadísticas**, en el menú principal, puedes ver qué se ha cantado en este ordenador.
Solo las canciones cantadas hasta el final cuentan para los récords y las clasificaciones.
En el historial también aparecen las canciones interrumpidas.

![El resumen de las estadísticas](pictures/statistics.jpg)

Desde la barra de la izquierda puedes abrir cualquiera de estas páginas.

| Página | Contenido |
|---|---|
| **Resumen** | Totales, gráficos, canciones más cantadas, cantantes más activos y mejores resultados |
| **Récords por canción** | El mejor resultado de cada canción y, en los duetos, uno por voz |
| **Resultados de UltraStar** | Todo lo [importado](#resultados-de-ultrastar). Solo aparece después de una importación |
| **Más cantadas** | Canciones ordenadas por el número de veces que se han cantado |
| **Artistas** | Artistas ordenados por el número de veces que se han cantado sus canciones |
| **Nunca cantadas** | Canciones que nadie ha cantado hasta el final |
| **Estrellas del canto** | Jugadores por número de interpretaciones. Elige uno para ver los detalles |
| **Mejor promedio** | Jugadores por puntuación media en cada nivel de dificultad |
| **Competiciones** | Victorias, competiciones en pausa y terminadas y sus clasificaciones |
| **Historial** | Todo lo que se ha cantado |

## Competiciones

![Historial de competiciones con los filtros de tipo y estado](pictures/contests.jpg)

En **Competiciones** ves la lista de cantantes. Elige un nombre para ver las competiciones de esa persona
o **Historial de competiciones** para ver la lista completa. Abre una competición para ver su clasificación.
Puedes filtrar ambas listas por modo y estado. Haz clic en un filtro para recorrer sus opciones o pulsa
`Intro`, elige con `←` y `→` y vuelve a pulsar `Intro`.

- Los cinco modos son Todos contra todos, Liga, Equipos, Tres en raya y Torneo.
- Las clasificaciones de Liga, Equipos y Tres en raya conservan los nombres de los equipos de esa competición.
- Los Challenge anteriores aparecen en Todos contra todos con sus resultados originales.
- Puedes reanudar una competición en pausa desde **Party**. Si la terminas antes de tiempo, nadie se lleva la victoria.
- Cuando alguien ocupa el puesto de otra persona, el puesto conserva los puntos. Cada canción sigue vinculada a quien la cantó.

## Los gráficos

- **Resultados por día, mes o año** muestra cuándo cantaste. El periodo que abarcan los resultados determina
  cuál de las tres escalas se usa. Los resultados de UltraStar aparecen en un tono más claro.
- **Distribución de los puntos** muestra cuántos resultados hay en cada tramo de mil puntos.
- Las barras junto a las cifras permiten comparar las filas de una lista.
- La página de cada jugador empieza con un gráfico de líneas que muestra los puntos de sus últimas canciones, hasta 40.

Elige un gráfico en el resumen para abrir la página correspondiente.

## Buscar en las estadísticas

- Escribe para buscar.
- Desplázate por las listas largas con la rueda del ratón o con la barra del borde derecho. Con `RePág`
  y `AvPág` saltas de diez en diez filas.
- En la barra de la izquierda, `↑` y `↓` cambian de página, `→` entra en ella y `←` vuelve a la barra.
- Pulsa `Intro` en el título de una columna para ordenar por ella. Vuelve a pulsar para invertir el orden.
- Pulsa `Intro` sobre un artista para ver sus canciones.
- Con `F2` puedes ver los resultados de un solo jugador.
- Usa **Filtros** para limitar la lista por grupo, dificultad, modo y otros criterios.
  **Restablecer filtros** vuelve a mostrarlo todo.

## Qué cuenta y cómo

- Los resultados nuevos cuentan para las estadísticas de canciones a partir de **100 puntos** por cantante.
  Los resultados anteriores y las importaciones se mantienen como están.
- Si cantan cuatro personas y una solo consigue 99 puntos, se cuentan una partida y tres interpretaciones.
  Si nadie llega a 100, tampoco se cuenta la partida.
- Las clasificaciones de Party y los resultados de las competiciones siguen las reglas del modo que estés jugando.
- Si dos resultados son iguales, el más antiguo conserva el récord.
- En un [dueto](duets.md), cada voz tiene sus propios récords.
- El historial sigue a la canción aunque cambies su ubicación en el disco. Puedes mover las carpetas de
  canciones y cambiarles el nombre sin perder el historial.

Estos resultados no cuentan como récords.

- Una canción en la que alguien haya cambiado la dificultad
- Un [medley](medley.md)
- El resultado de un jugador cuyo micrófono no funcionaba
- Una canción sin [bono de frase](settings.md#bono-de-frase) o con [Cantar juntos](settings.md#cantar-juntos) activado
- Una ronda de competición que haya terminado antes de tiempo, se haya jugado con hándicap o se haya
  jugado fuera de los [doce modos con récords por canción](modes.md#récords-por-canción)

## Resultados de UltraStar

UltraStar Deluxe guarda los resultados en el archivo `Ultrastar.db`. Arrástralo a la ventana del juego
en las estadísticas, el menú principal y sus páginas o los ajustes. También puedes elegir
**Importar / Exportar** al final de la barra de la izquierda y después **Importar resultados**.
**Ajustes → Selección de canciones → Resultados de UltraStar** abre el mismo cuadro de diálogo.
El juego solo lee el archivo.

El archivo suele estar en una de estas carpetas. Si solo descomprimiste UltraStar, está junto al programa.

| Sistema | Carpeta |
|---|---|
| Windows | `%APPDATA%\ultrastardx` |
| macOS | `~/Library/Application Support/UltraStar Deluxe`, en versiones antiguas `UltraStarDeluxe` seguido de un número |
| Linux | `~/.ultrastardx` |

Antes de guardar nada, puedes comprobar las coincidencias.

- UltraStar solo identifica a los cantantes por el nombre. Para cada nombre, elige uno de tus perfiles, crea uno
  nuevo o conserva el nombre. En las estadísticas, un nombre cuenta igual que un perfil. Si hay un perfil con el
  mismo nombre, el juego te lo propone.
- Las canciones se buscan por artista y título. Si hay varias con los mismos datos, elige la correcta.
- Los resultados sin canción se conservan hasta que la canción aparezca en tus carpetas.
- Si el archivo tiene filas sin un resultado válido, por ejemplo sin puntos, verás cuántas son. Esas filas se omiten.

Los resultados importados cuentan como los demás. Aparecen junto a la canción, en las listas de mejores
resultados y como récord que batir. Las reglas de puntuación de UltraStar son algo distintas.
En un dueto, el resultado cuenta para la voz que se cantó.

Al terminar la importación, elige **Ver los resultados** para abrir su página en las estadísticas.
Los récords, los promedios, los gráficos y los recuentos de partidas por canción y de interpretaciones por
persona incluyen ambos juegos. Los resultados de una misma canción con la misma fecha y hora pertenecen
a una sola ronda. **Historial** solo incluye lo cantado aquí. En la página de cada jugador o canción también
aparecen los resultados de UltraStar.

Puedes volver a importar el mismo archivo, por ejemplo después de otra noche con UltraStar. No se duplica
nada y las opciones que elegiste la última vez ya están seleccionadas.
**Quitar los resultados importados** los retira todos.

**Importar / Exportar → Exportar resultados** crea un archivo `Ultrastar.db` con los resultados de aquí
y los importados de UltraStar. Solo incluye los resultados que cuentan aquí. Si ya hay un archivo con ese
nombre en la carpeta, el nuevo lleva un número y el anterior queda intacto. Al terminar verás el nombre del
archivo nuevo y su carpeta. Para usarlo, cierra UltraStar, guarda una copia de su archivo y pon el nuevo
en su lugar con el nombre `Ultrastar.db`. Si no has importado antes tus resultados de UltraStar, el archivo
nuevo no los incluye. Tampoco incluye las valoraciones de las canciones. El número de veces que se ha
cantado cada canción se calcula a partir de los resultados.

<!-- id: DeleteResults -->
## Eliminar resultados

Elige una fila y pulsa `Supr` o abre **Eliminar resultados** en la barra de la izquierda. Con el ratón, abre
la ronda y haz clic en el cantante. Verás qué puedes eliminar desde esa fila y cuántos resultados abarca
cada opción.

- Solo este resultado
- Todos los de ese día
- Todos los de esa canción. Un dueto y su versión para una sola persona cuentan como dos canciones
- Todos los de ese cantante
- Todos los resultados

Después, el juego te pide confirmación.

- Las demás personas que cantaron conservan sus resultados y sus victorias o derrotas en la competición.
  Una ronda sin resultados desaparece y la competición desaparece con su última ronda. Hasta entonces se
  conserva su clasificación final.
- En los Challenge jugados con la versión 1.4.2 o anterior, cada duelo solo cuenta mientras se conserven ambos resultados.
- Los perfiles se conservan. En [Perfiles](players.md#perfiles) puedes ver cómo eliminarlos.
- Los resultados de UltraStar también se eliminan. Puedes recuperarlos importando de nuevo el mismo archivo.

Cada vez que inicias el juego, antes de la primera eliminación se copian todas las estadísticas en el archivo
`statistics.before-delete.sqlite3`. Esta copia sustituye a la anterior. Si no se puede guardar la copia, no se
elimina nada. Para recuperarlo todo, cierra el juego, elimina el archivo `statistics.sqlite3` de la
[carpeta de datos](data.md#dónde-están-los-datos) y, si existen, los dos archivos que terminan en `-wal` y `-shm`.
Después, cambia el nombre de la copia a `statistics.sqlite3`. Perderás los resultados de las canciones que
hayas cantado desde que se hizo la copia.

## Si no se puede guardar un resultado

El juego te avisa. Pulsa `F5` para volver a intentarlo o `F6` para seguir sin guardar el resultado.
Si intentas salir con resultados sin guardar, se abren las estadísticas con un aviso.
En ese momento, `Q` cierra el juego sin guardarlos.

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
