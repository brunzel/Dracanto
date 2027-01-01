# Editor de canciones

El editor te permite corregir las notas y la letra de una canción. Elige la canción en la
selección de canciones y pulsa `Ctrl+E` (`Cmd+E` en un Mac) o elige **editar** en la parte
inferior de la pantalla. Con un mando, elige **Menú de la canción → Editar canción**.
No puedes editar canciones desde las listas de Medley o Challenge.

Funciona como el editor de *UltraStar Deluxe Challenge, Medley & Duet Mod*, con las mismas
teclas. Pulsa `F1` o `Tab` para ver los comandos, los atajos de teclado y los botones del mando.
El símbolo de View o Share/Create identifica los comandos de **Acciones y ayuda**.

En el [menú de la canción](song-selection.md#menú-de-la-canción), la opción se llama **Editar canción**.
Puedes editar mientras se carga la música e incluso si no se puede reproducir.

## Qué ves

- **Arriba** aparece la canción con los BPM, el GAP y el VideoGap, y los valores de la nota
  seleccionada. **Cambio de frase** indica en qué beat aparece la frase. Una barra muestra lo
  que cantas. El aviso **Sin guardar** indica que hay cambios pendientes de guardar.
- **En el centro** ves las notas de la frase actual. Las doradas tienen una estrella, las de
  freestyle solo tienen un contorno fino y las de rap se dividen en bloques. Una nota sin
  duración es una marca alta y estrecha. El nombre de cada nota (C, C#, D…) aparece dentro
  o encima de ella. La octava se indica en el borde izquierdo. Unas banderas marcan el inicio
  de la vista previa y del medley.
- **Debajo** ves una barra con todas las frases de la canción y las sílabas de la frase
  actual. En la barra, una flecha indica dónde empieza la vista previa y dos corchetes marcan
  el principio y el final del medley. Si falta una marca, aún no se ha definido.
- **Al pie** están los botones con sus teclas y los mensajes.

![El editor de canciones con las notas de una frase y las herramientas a su alrededor](pictures/editor.jpg)

## Con un mando

Abre **Editar canción** en el menú de la canción. Pulsa **View** en Xbox o **Share/Create**
en PlayStation para abrir la lista de acciones. Elige un comando y confirma. Los botones
que ves en el editor dependen de los [ajustes del mando](gamepad.md).

| Xbox | PlayStation | Efecto |
|---|---|---|
| Cruceta, stick izquierdo | Cruceta, stick izquierdo | Moverte entre notas y frases |
| A | Cruz | Reproducir la nota |
| X | Cuadrado | Reproducir la frase |
| LT, RT | L2, R2 | Bajar o subir el tono o ajustar el VideoGap mientras ves el vídeo |
| LB, RB | L1, R1 | Deshacer, rehacer |
| Pulsar un stick | Pulsar un stick | Escribir la sílaba |
| Y | Triángulo | Abrir **Comandos y teclas** |
| Menu | Options | Guardar |
| B | Círculo | Cancelar o salir |

Para cambiar el tempo, elige **Escribir los BPM** en la lista de acciones. Pulsa **Menu**
u **Options** para terminar de escribir. Atrás oculta el teclado. Pulsa un stick para seguir
escribiendo, confirma para aceptar el texto o el número o vuelve atrás otra vez para cancelar
el cambio.

En **Comandos y teclas**, confirma para ejecutar el comando seleccionado. Para cambiar el atajo,
elige **Cambiar** o **Añadir**. Izquierda y derecha seleccionan una tecla. Arriba y abajo
avanzan de diez en diez. Los símbolos de arriba indican cómo activar o desactivar Mayús,
Ctrl y Alt. Confirma la combinación para asignarla. Cambiar un atajo no afecta a los botones del mando.

## Desplazarte por la canción

Con `←` y `→` pasas de una nota a otra y con `↑` y `↓` cambias de frase. Mantén pulsada
una tecla para seguir avanzando. También puedes hacer clic en una nota, una sílaba o una
frase de la barra y usar la rueda para cambiar de frase. Haz doble clic en una sílaba para
escribirla.

## Arrastrar notas

Mantén pulsada una nota con el ratón y muévela hacia los lados o hacia arriba y abajo para
cambiar el tono. Arrástrala por el extremo izquierdo o derecho para mover solo ese extremo.
El primer movimiento fija la dirección. La nota se desplaza en beats y semitonos enteros.

- Mientras sujetas la nota, `Esc` o un clic derecho la devuelven a su sitio. Después, `Ctrl+Z`
  deshace todo el arrastre.
- Es más fácil agarrar los extremos de una nota corta si primero haces clic en ella para seleccionarla.
- Al llegar al borde de la pantalla, la nota sigue avanzando sola.

## Escuchar

`P` reproduce la frase actual desde la primera nota, con un clic al inicio de cada nota.
La barra espaciadora o un doble clic reproducen solo la nota seleccionada. Si mantienes
pulsada `Mayús`, oyes las notas al [piano](settings.md#notas-en-el-editor) en lugar de la
canción. Con `Ctrl+Mayús` oyes ambos. `Alt+P` reproduce desde esta frase hasta el final de
la canción y `Alt+J` reproduce el medley.

Una línea blanca indica por dónde va la canción y el cursor la sigue.

- Las marcas, como `G` para una nota dorada, se aplican a la nota que oyes y la canción continúa.
- La primera pulsación de `←` o `→` solo detiene la reproducción. Si sigues en la frase donde
  empezaste, el cursor vuelve a la nota inicial. En otra frase se queda en la última nota que oíste.
- `↑` y `↓` también detienen la reproducción y cambian de frase al instante.

La canción empieza a la mitad de volumen. `RePág` y `AvPág` cambian el volumen de la canción.
Los clics y las notas mantienen el suyo. Aquí el [desfase de imagen](settings.md#desfase-de-imagen)
solo desplaza la imagen. Cada tecla actúa sobre la nota que oyes.

## Sincronizar el vídeo con la canción

`V` reproduce la canción desde esta frase y muestra el vídeo arriba a la derecha.
`Mayús+V` añade los clics. Vuelve a pulsar `V` para empezar de nuevo desde la frase en la
que lo pulsaste por primera vez.

- `8` y `7` cambian el VideoGap en pasos de 10 ms mientras ves el vídeo, de 100 ms con `Mayús`
  y de un segundo con `Ctrl`. Si los labios se mueven demasiado tarde, pulsa `8`. Si se
  mueven demasiado pronto, pulsa `7`.
- `N` cierra el vídeo y la canción sigue sonando.

## Introducir las notas cantando

Mientras la canción está abierta, el editor escucha el micrófono del jugador 1. No usa
móviles. La barra de arriba a la derecha indica el tono que cantas con su número y su nombre.
Las pequeñas marcas bajo la barra indican la nota seleccionada en todas las octavas para
que veas cuánto te desvías.

- `N` asigna a la nota seleccionada el último tono que has cantado. No importa en qué octava
  cantes. El editor elige la más cercana al tono anterior de la nota.
- `Mayús+N` reproduce la frase y graba tu voz. `Alt+N` hace lo mismo desde aquí hasta el final
  de la canción. Tu voz aparece como un trazo detrás de las notas. No modifica ninguna nota
  y se conserva hasta la siguiente grabación.
- Al final de la frase, la canción sigue sonando un momento porque tu voz llega con retraso.
- Cualquier tecla termina la grabación, salvo `Mayús`, `Ctrl` y `Alt` por separado, la tecla
  de pantalla completa y las de captura de pantalla, `F12` o `Impr Pant`.

> Usa auriculares para que el micrófono no capte la canción de los altavoces. Si no tienes,
> baja el volumen de la canción con `AvPág` y sube el [umbral de ruido](settings.md#umbral-de-ruido).
> Algunos auriculares Bluetooth suenan peor al usar su propio micrófono. En ese caso, elige
> otro micrófono para el jugador 1.

Si el trazo siempre aparece un poco tarde, aumenta el [retardo del micro](microphones.md#tres-valores-debajo-del-canal)
que estás usando. Si está [silenciado o no funciona](microphones.md#mensajes-sobre-los-micrófonos),
verás un mensaje en lugar de la barra.

## Escribir la letra

Pulsa `F4` para escribir el texto de la nota seleccionada y `F4` o `Intro` para terminar.
Un espacio antes o después de una sílaba separa las palabras. Mientras escribes, los espacios
se indican con puntos.

## Duetos

En un dueto ves las dos voces, la voz 1 arriba y la voz 2 abajo. Las teclas actúan sobre la
voz iluminada. Cambia de voz con `Mayús+↑` y `Mayús+↓` o haz clic en la otra. Solo se oyen
los clics y las notas de la voz iluminada. Lo que afecta a toda la canción, como los BPM y el
GAP, cambia para ambas.

- `Ctrl+Mayús+D` convierte una canción en dueto. Al principio las dos voces cantan lo mismo.
  Después puedes cambiarlas o borrar frases de una de ellas. Como dueto, la canción deja
  de aparecer en las competiciones y en Medley.
- En un dueto, `Ctrl+Mayús+D` lo convierte de nuevo en una canción normal. Solo se conserva
  la voz 1. Con `Ctrl+Z` recuperas la voz 2.
- Los récords anteriores a la conversión en dueto pertenecen a la voz 1. Al guardar un dueto
  como canción normal, se conservan los récords de la voz 1.
- Por defecto, Dracanto usa una canción normal y un dueto por carpeta. Si la carpeta ya
  contiene otro dueto, el editor te indica cuál aparecerá en la lista de canciones.
  Para conservar los dos, mueve uno a su propia carpeta o activa
  [Todas las versiones de una canción](settings.md#todas-las-versiones-de-una-canción).

<!-- id: SaveAndLeave -->
## Guardar y salir

`S` guarda la canción. El editor solo reescribe las líneas que has modificado.

- Al guardar por primera vez, el editor conserva el archivo anterior como `Artist - Title.txt.bak`.
  Esta copia nunca se sobrescribe. Para volver a ella, borra el archivo `.txt` y quita `.bak`
  del nombre de la copia.
- Si la canción contiene errores, como una nota que se solapa con la siguiente, se guarda
  igualmente. El mensaje indica cuántos errores hay y dónde está el primero.
- Si otro programa ha cambiado el archivo mientras tanto, el editor pregunta antes de sobrescribirlo.
- Si el archivo o la carpeta están protegidos contra escritura, el editor te avisa al abrir la canción.
- Los récords, los resultados y la marca de favorito pasan a la canción modificada. Si hay
  otra copia de la antigua en la biblioteca, los resultados se quedan con esa copia. Lo mismo
  ocurre si modificas el archivo con otro programa. El juego lo detecta la próxima vez que
  lea las canciones, siempre que el archivo conserve su nombre y la canción su título o su artista.

Con `Esc` o un clic derecho, el editor te pregunta si quieres salir. Los cambios sin guardar
se conservan. La próxima vez que abras la canción, el editor te los ofrecerá y podrás
recuperarlos con `Ctrl+Y`. Esto también funciona tras un cierre inesperado. Como mucho,
perderás los últimos cinco segundos. Los nuevos cambios sin guardar de una canción sustituyen
a los anteriores. Si guardas o deshaces los nuevos, el editor vuelve a ofrecerte los anteriores
hasta que los recuperes una vez.

<!-- id: Midi -->
## Canciones a partir de archivos MIDI

Puedes crear una canción a partir de un archivo MIDI con melodía. Elige **Canción de un archivo MIDI**
en el menú de la canción o pulsa `Ctrl+M` en la selección de canciones. En un Mac también se
usa `Ctrl+M` porque macOS se reserva `Cmd+M`. También puedes soltar un archivo con extensión
`.mid`, `.midi` o `.kar` en la ventana.

1. **Elige el archivo.** Muévete con las flechas. `Intro` abre un archivo o carpeta y
   `Retroceso` sube a la carpeta superior. Por encima de la carpeta raíz encontrarás tus
   carpetas personales y las unidades de disco.
2. **Comprueba el artista y el título.** Puedes cambiar ambos. La canción necesita los dos.
3. **Marca las pistas.** En la columna **Notas**, marca la pista de la melodía y en
   **Letra cantada**, la de la letra. El juego marca las que mejor encajan. Con **Reproducir**
   escuchas una pista y con **Reproducir la melodía**, la melodía que tendrá la canción.
4. **Guardar como canción** crea el archivo de texto junto al archivo MIDI. Nunca sustituye un archivo.

Con un mando, pulsa **X** o **Cuadrado** para subir una carpeta. Los gatillos pasan de página y
los botones superiores saltan al principio o al final. Para escribir, elige el artista o el título
y confirma o pulsa un stick.

La canción aún necesita una grabación en la misma carpeta y con el mismo nombre que el archivo
MIDI, por ejemplo en MP3. Si está ahí y la carpeta está dentro de tu carpeta de canciones,
la canción aparece enseguida en la lista. Ábrela en el editor y ajusta el GAP, porque el
archivo MIDI no indica cuándo empieza la grabación.

Si ahora hay más de una canción normal en la carpeta, la página indica cuál aparecerá en la lista
a partir del próximo inicio. Con [Todas las versiones de una canción](settings.md#todas-las-versiones-de-una-canción)
aparecerán todas.

Solo se puede cantar una nota a la vez, así que de cada acorde se conserva la nota más aguda.
Esta página lee archivos MIDI de los formatos 0 y 1 de hasta 16 MB.

<!-- id: ChartCheck -->
## Comprobar un archivo de canción

**Comprobar archivo**, en el menú de la canción (`F8`), busca errores en las notas de la canción
seleccionada. No modifica nada.

- **Calidad** es un valor del 0 al 100 % calculado a partir de cinco criterios. Son
  **Sin errores en las notas**, **Beats precisos (BPM)**, **Pausas entre las notas**,
  **Ningún salto sin pausa** y **Mejores resultados hasta ahora**. El que más pesa es Beats precisos.
- **A la derecha** ves las cifras de la canción, incluidos los BPM, las frases, las notas,
  las notas doradas, las notas sin pausa y los saltos.
- **Debajo** aparece cada error con su ubicación. También se indican los archivos y etiquetas
  que faltan y las etiquetas que el juego no reconoce.

Usa `↑` y `↓` o `RePág` y `AvPág` para desplazarte. `Intro` abre la canción en el editor y
`Esc` vuelve a la lista de canciones. Con un mando, usa los gatillos para pasar de página y
confirma para editar. El editor no está disponible mientras preparas un medley.

## Todas las teclas

Estas son las teclas predeterminadas. Se refieren a posiciones en un teclado de EE. UU.
En otros teclados, usa la tecla que ocupe el mismo lugar. Solo deshacer y rehacer siguen las
letras `Z` y `Y`. En un Mac, `Cmd` funciona como `Ctrl` salvo donde el sistema lo necesite.
Si tu teclado no tiene `Supr`, usa `Retroceso`.

| Tecla | Efecto |
|---|---|
| `F1` o `Tab` | Mostrar los comandos y sus teclas |
| `←` `→` | Nota anterior o siguiente |
| `↑` `↓` | Frase anterior o siguiente |
| `S` | Guardar |
| `Mayús+S` | Guardar con `#RELATIVE` |
| `R` | Volver a cargar la canción desde el archivo |
| `Ctrl+Z`, `Ctrl+Y` | Deshacer, rehacer |
| `Esc` | Salir |

### Teclas para escuchar

| Tecla | Efecto |
|---|---|
| `Espacio` | Reproducir la nota |
| `P` | Reproducir la frase con un clic en cada nota |
| `Alt+P` | Reproducir desde esta frase hasta el final de la canción |
| Las mismas con `Mayús` | Escuchar las notas en lugar de la canción |
| Las mismas con `Ctrl+Mayús` | Escuchar la canción y las notas |
| `V`, `Mayús+V` | Reproducir con vídeo o con vídeo y clics |
| `Alt+J` | Reproducir el medley |
| `Mayús+N`, `Alt+N` | Reproducir la frase o el resto de la canción y grabar tu voz |
| `RePág` `AvPág` | Volumen de la canción |
| `←` `→` | Parar |

### Teclas para las notas

| Tecla | Efecto |
|---|---|
| `Ctrl+↑` `Ctrl+↓` | Cambiar el tono de la nota |
| `N` | Asignar a la nota el último tono que has cantado |
| `Ctrl+RePág` `Ctrl+AvPág` | Cambiar el tono de la frase, una octava entera con `Mayús` |
| `Ctrl+Alt+RePág` `Ctrl+Alt+AvPág` | Cambiar el tono de toda la voz, una octava entera con `Mayús`. También sirven `+` y `-` del teclado numérico |
| `Mayús+←` `Mayús+→` | Mover la nota |
| `Ctrl+←` `Ctrl+→` | Mover el inicio de la nota |
| `Alt+←` `Alt+→` | Mover el final de la nota |
| La tecla a la izquierda de `1` | Alargar la nota |
| `Ctrl+Alt+Mayús+←` `Ctrl+Alt+Mayús+→` | Mover todas las notas a partir de aquí |
| `G`, `F` | Nota dorada, nota freestyle |
| `Ctrl+/` | Dividir la nota |
| `Ctrl+Supr`, `Mayús+Supr` | Borrar la nota o la frase |

### Teclas para la letra y las frases

| Tecla | Efecto |
|---|---|
| `F4` | Escribir el texto |
| `.` | Desplazar el texto desde aquí a las notas siguientes de la frase |
| `/` | Empezar una frase nueva aquí |
| `Mayús+/` | Unir la frase con la siguiente |
| `T` | Recalcular todos los cambios de frase |
| `C`, `Mayús+C` | Poner en mayúscula la inicial de cada frase, quitar espacios innecesarios |
| `Ctrl+C` | Marcar la frase para pegarla |
| `Ctrl+V` | Pegar el texto |
| `Ctrl+Alt+V` | Pegar las notas |
| `Ctrl+Mayús+V` | Pegar ambos |
| `Ctrl+Mayús+4` `Ctrl+Mayús+5` | Pegar 4 o 5 frases sobre las existentes a partir de aquí |
| `Ctrl+Alt+Mayús+4` `Ctrl+Alt+Mayús+5` | Pegar lo mismo sobre esta frase y en frases nuevas a continuación |

### Canción

| Tecla | Efecto |
|---|---|
| `F5` | Escribir los BPM sin desplazar las notas. También puedes hacer clic en los BPM |
| `=` `-` | Subir o bajar los BPM en pasos de 0,05, de 1 con `Mayús` o de 0,01 con `Ctrl` |
| `Mayús+M`, `Mayús+D` | Duplicar los BPM o reducirlos a la mitad sin desplazar las notas |
| `0` `9` | Aumentar o reducir el GAP en pasos de 10 ms o de 1000 ms con `Mayús` |
| `8` `7` | Aumentar o reducir el VideoGap en pasos de 10 ms, de 100 ms con `Mayús` o de 1000 ms con `Ctrl` |
| `K`, `Mayús+K` | Marcar o quitar el inicio de la vista previa, ir a ese punto |
| `A`, `Mayús+A` | Marcar o quitar el inicio y el final del medley |
| `J`, `Mayús+J` | Ir al inicio o al final del medley |

### Teclas para duetos

| Tecla | Efecto |
|---|---|
| `Ctrl+Mayús+D` | Convertir una canción en dueto o un dueto en una canción normal |
| `Mayús+↑` `Mayús+↓` | Ir a la voz 1 o 2 |
| `Ctrl+Mayús+↑` `Ctrl+Mayús+↓` | Copiar la frase a la voz 1 o 2 |
| `Ctrl+Alt+Mayús+↑` `Ctrl+Alt+Mayús+↓` | Mover la frase a la voz 1 o 2 |

## Personalizar las teclas

Pulsa `F1` o `Tab` en el editor y elige un comando. Cada cambio se guarda al instante.

| Tecla | Efecto |
|---|---|
| `↑` `↓`, `RePág` `AvPág`, `Inicio` `Fin` | Elegir un comando |
| `F2` | Pulsar nuevas teclas para sustituir las anteriores |
| `Mayús+F2` | Pulsar más teclas y conservar las anteriores |
| `Supr` | Quitar las teclas del comando. Si no tienes esta tecla, haz clic en **Quitar**, porque `Retroceso` cierra la lista |
| `F9`, `Mayús+F9` | Restablecer las teclas predeterminadas de este comando o de todos |
| `F1`, `Tab` o `Esc` | Cerrar la lista |

- **Teclas ya asignadas.** La lista indica qué otro comando las usa. `Intro` se las quita
  y `Esc` deja todo como está.
- **Teclas que no se pueden cambiar.** `Tab` siempre abre la lista, `Esc` siempre sale,
  `F12` siempre guarda una captura de pantalla y la tecla de pantalla completa no cambia.
- **El comando que abre el editor** necesita al menos una tecla y no puede usar ninguna
  que ya se use en la selección de canciones.
- **¿No pasa nada al pulsar las teclas nuevas?** Las usa tu sistema. Elige otras o cambia
  el atajo en los ajustes del sistema. En Linux con GNOME, `Ctrl+Alt+Mayús` y una flecha
  suelen mover la ventana a otro espacio de trabajo. macOS se reserva algunas combinaciones
  de `Ctrl` y una flecha. En esos casos funciona `Cmd`.
- **Símbolos de la lista.** Un punto precede a los comandos cuyas teclas has cambiado.
  Las teclas tachadas hacen otra cosa en tu teclado.
- **En Linux**, el juego averigua qué pone en una tecla cuando la pulsas. Hasta entonces,
  la lista muestra su nombre según la distribución de un teclado de EE. UU.

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
