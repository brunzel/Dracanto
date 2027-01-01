# Canto

Tras una cuenta atrás de tres segundos empieza la canción. Canta las notas cuando
lleguen a la línea.

![Dos jugadores durante una canción con sus puntos arriba, las notas en el centro y la letra debajo](pictures/singing.jpg)

1. **La línea.** Canta lo que está sobre ella en este momento. El disco de color de cada
   jugador muestra el tono de su voz. El color dentro de una nota indica qué parte ha acertado.
2. **Una nota dorada.** Vale el doble. Sus palabras están subrayadas.
3. **Los puntos** de un jugador, con estrellas que se van encendiendo. Una corona señala a
   quien va en cabeza. Al principio, un trofeo con un nombre indica quién tiene el récord.
   Si lo bates, aparece **¡Nuevo récord!**
4. **El indicador de la frase.** Se llena mientras cantas. Al llegar a la segunda marca ya
   tienes asegurado el [bono de frase](scoring.md#puntos) completo.
5. **La letra** de esta frase y de la siguiente.
6. **La canción**, con las partes que has cantado y cómo te han salido.

## Qué más verás

- **Una estrella blanca** en la esquina superior derecha de una nota indica que la has acertado de principio a fin.
- **Una explosión de estrellas** aparece cuando aciertas todas las notas de la frase de principio a fin.
- Las **notas doradas** llevan estrellas que giran. Al acertar una de estas notas saltan
  chispas que se llevan las estrellas. Si la aciertas entera, verás una pequeña explosión.
- Las **flechas** indican si debes cantar más agudo o más grave.
- Los **elogios** aparecen al final de una frase y van de *¡Casi!* a *¡Impecable!* Tú eliges
  [en qué frases](settings.md#elogios-por-frase) aparecen.
- Las **rachas** cuentan cuántas notas aciertas seguidas a partir de cinco. Puedes
  [desactivarlas](settings.md#racha).
- **Tu voz** aparece un poco por detrás de la posición actual porque el micrófono necesita
  algo de tiempo. Lo que ves dibujado ya es definitivo.
- En las **partes de rap** tienes que usar la voz, pero el tono no importa.
- **Tras un silencio largo**, una luz avanza hacia la primera palabra y unos puntos marcan
  la cuenta atrás hasta tu entrada.
- **En una pausa larga** y antes de una introducción larga, las notas dejan espacio al
  vídeo. Vuelven a aparecer cuatro segundos antes de que te toque cantar.
- Las **introducciones, pausas y finales largos** se pueden
  [saltar automáticamente](settings.md#saltar-la-introducción).

![Seis jugadores cantan la misma canción con una partitura compartida](pictures/six-singers.jpg)

En los [ajustes](settings.md#canto) también puedes activar una barra para las últimas
frases, ver los nombres de las notas en lugar de las palabras, elegir otros efectos para la
letra y dar a cada cantante su propia partitura.

## Retro

En la [pantalla de canto](settings.md#pantalla-de-canto) **Retro**, cada frase permanece fija,
como en la versión CMD de UltraStar Deluxe. La letra aparece en una barra fija y en los
duetos cada voz tiene la suya. La barra inferior muestra qué partes has cantado y cómo
te han salido, como en la pantalla normal.

![Dos jugadores en la pantalla de canto Retro, cada uno con sus propias notas y la letra debajo](pictures/retro.jpg)

## Teclas

| Tecla | Efecto |
|---|---|
| `P` o `Espacio` | pausar |
| `S` | saltar una pausa larga o ir a los resultados tras la última nota |
| `V` | cambiar de [vista](settings.md#vista) entre todo, notas y letra o solo la letra |
| `N` | ocultar las notas. Cada pulsación oculta también los puntos, luego la letra y después el tiempo. La siguiente vuelve a mostrarlo todo |
| `L` | ocultar o mostrar solo la letra |
| `K` | quitar la voz de la canción o recuperarla |
| `U` `I` | bajar o subir la voz original |
| `RePág` `AvPág` | volumen de la canción |
| `W` | activar o desactivar la [cámara](camera-and-recording.md) |
| `A` | cambiar el ajuste del vídeo a la pantalla. El juego lo recuerda para esta canción |
| `E` | abrir los [ajustes](settings.md#durante-una-canción) mientras la canción espera |
| `D` | cambiar la dificultad para todos. El resultado ya no cuenta como récord |
| `Esc` | salir de la canción |

Con un [mando](gamepad.md#al-cantar), pulsa **Menu/Options** para pausar o continuar.
**LB/L1** cambia la vista. **RB/R1** quita o recupera la voz original. **LT/L2** baja su
nivel y **RT/R2** lo sube, incluso durante la pausa.

Los botones de arriba muestran la vista actual y el nivel de la voz original en porcentaje.
**Normal** y **Retro** recorren las mismas vistas en el mismo orden. **Todo** muestra los
marcadores completos y los efectos. **Notas y letra** reúne el nombre y la puntuación de
cada cantante en una sola línea. **Solo la letra** oculta las notas y los puntos.
La puntuación sigue contando en todas las vistas.

`N` y `L` tienen efecto hasta el final de la canción. En las competiciones se desactivan
ambas teclas y `V` alterna entre **Todo** y **Notas y letra**.

Cuando empieza a atenuarse la voz, en la esquina inferior izquierda aparecen durante
cinco segundos la fuente y el nivel de **Voz original**. Cada cambio reinicia esos cinco
segundos. El indicador se oculta durante la carga y cuando suena la mezcla original al 100 %.

Pulsa `U` para bajar la voz o `I` para subirla. Cada pulsación cambia el nivel en cinco
puntos porcentuales. El volumen de la canción se mantiene. También sirven `Mayús+AvPág`
y `Mayús+RePág`. `K` alterna temporalmente entre el 0 % y tu nivel. Si tu nivel es del 0 %,
`K` restaura la mezcla original.

Con **HTDemucs** o una **Pista instrumental** incluida en la canción, al 0 % solo suena
el acompañamiento. Si no hay pistas separadas ni está activada la
[separación de voz](settings.md#separación-de-voz), el mismo control atenúa el centro de
la grabación estéreo (**Stereo**). El filtro actúa con más intensidad al 0 % y también
puede atenuar instrumentos.

## Pausa

En la fila **Voz original** siempre ves el estado, el control deslizante y el porcentaje.
Haz clic en las flechas de esa fila o selecciónala con `↑` y `↓` y ajusta el nivel con
`←` y `→`. Los atajos también funcionan aquí. La canción sigue en pausa. Dracanto guarda
el nivel del control. El filtro estéreo no tiene efecto en canciones mono sin pistas separadas.

Al pausar, la puntuación se detiene al instante y el sonido se desvanece. Puedes cambiar
el retardo del micro de cada cantante y el tamaño de la letra, abrir los
[ajustes](settings.md#durante-una-canción) o salir de la canción. También puedes volver
a empezar salvo en Challenge, Equipos y Medley. Las puntuaciones ocultas siguen ocultas.

Al continuar, el vídeo repite hasta tres segundos y el sonido vuelve poco a poco. La letra,
la sílaba resaltada y las notas se quedan donde hiciste la pausa. Retoma el canto en ese
punto cuando termine la cuenta atrás. El micrófono ya está escuchando. La puntuación se
reanuda justo donde hiciste la pausa. Se conservan todos los aciertos y fallos anteriores
de esta canción.

Si desconectas los auriculares o los altavoces, la canción continúa por la salida de audio
actual del sistema.

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
