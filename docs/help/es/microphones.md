# Micrófonos

Puedes conectar los micrófonos antes o después de iniciar el juego. Dracanto los busca en
la selección de jugadores y en la página de micrófonos y los asigna automáticamente.
Primero asigna un jugador a cada dispositivo. Solo usa un segundo canal si hay más jugadores
que dispositivos. Si se agotan los canales, varios jugadores pueden compartir la primera
entrada automática. Tres juegos de dos micrófonos inalámbricos bastan para seis cantantes.

## Asignar y probar

Abre **Ajustes → Micrófonos → Asignar y probar micrófonos**.

![Página que muestra el nivel y el tono de cada micrófono](pictures/microphones.jpg)

1. Elige al jugador con las teclas `1`–`6`.
2. Elige el dispositivo con `↑` y `↓`.
3. Elige el canal con `←` y `→`. Los juegos de dos micrófonos inalámbricos suelen enviar
   la señal de cada uno por un canal distinto del mismo dispositivo.
4. Canta una nota. La página muestra el nivel y el tono. El verde indica que estás a
   10 cents o menos de la nota exacta y el dorado, a 25 o menos. Un cent es la centésima
   parte de un semitono.

Si el canal ya está ocupado, Dracanto te pregunta antes de cambiarlo. **Cancelar** mantiene
todas las asignaciones. **Reasignar** da el canal al jugador seleccionado. El anterior
queda **Sin micrófono** hasta que le asignes uno, incluso si reinicias el juego.

Pulsa **Esc**, haz clic derecho o pulsa el botón de retroceso del mando para cancelar.
Luego puedes saltarte ese canal con las flechas o la cruceta. El juego recuerda tu
elección incluso mientras el dispositivo está desconectado.

Los micrófonos del ordenador siguen asignados a los puestos **P1** a **P6** cuando los
cantantes cambian de sitio. Solo los micrófonos de los móviles siguen a sus cantantes.
En Open Mic, los invitados también pueden elegir una entrada local. Si unos ajustes antiguos
asignan el mismo canal a dos puestos, solo el primero recibe sonido. Selecciona el puesto
que quieras cambiar y elige otro canal.

También puedes comprobar los micrófonos en la selección de jugadores. El símbolo de cada
cantante se llena con su voz.

### Ocultar dispositivos

Muchos programas añaden micrófonos que nadie usa para cantar, por ejemplo para el control
remoto o las videollamadas. Haz clic en el ojo junto al dispositivo o selecciónalo con `↑`
y `↓` y pulsa `Supr`. Ya no se asignará a ningún jugador ni se podrá elegir en
[Open Mic](open-mic.md) ni en los móviles.

Los dispositivos ocultos aparecen en gris al final de la lista de esta página. Puedes
volver a mostrarlos allí de la misma forma. Si un jugador tenía asignado ese dispositivo,
lo recupera.

## Tres valores debajo del canal

`Tab` te lleva del canal a los tres valores que hay debajo. El **retardo del micro** corresponde
al micrófono del jugador seleccionado. Cada micrófono tiene el suyo. Los otros dos valores
se aplican a todos y también están en los [ajustes](settings.md#micrófonos).

| Valor | Intervalo | Cuándo cambiarlo |
|---|---|---|
| **Umbral de ruido** | de −60 a −20 dB, normalmente −40 | Súbelo si el sonido de los altavoces da puntos. Bájalo si el juego no detecta una voz suave. |
| **Retardo del micro** | de 0 a 500 ms por micrófono, inicialmente 200 | Súbelo si tu voz aparece demasiado tarde sobre las notas, por ejemplo con un micrófono inalámbrico. |
| **Desfase de imagen** | de −300 a +300 ms, normalmente 0 | Si la imagen no coincide con el sonido, por ejemplo en un televisor. |

**Para ajustar el desfase de imagen**, pulsa `Tab` hasta seleccionar **Desfase de imagen**.
Observa el disco que parpadea y escucha el clic. Aumenta el valor si el disco se ilumina
demasiado tarde y redúcelo si se ilumina demasiado pronto. El desfase desplaza las notas,
la letra y el vídeo. No afecta a la puntuación.

Si el juego oye todos los micrófonos demasiado bajos, sube la
[amplificación del micro](settings.md#amplificación-del-micro). Tras una canción, puede que el
juego te sugiera un [retardo del micro](scoring.md#retardo-del-micro) más adecuado.

### Ajuste automático al cantar

Dracanto busca en cada micrófono la canción que está sonando. Cuando la reconoce con
claridad, atenúa el sonido de los altavoces antes de detectar el tono. Si las mediciones
son estables, ajusta poco a poco la sincronización de la puntuación. El retardo guardado se
conserva. Se aplica al principio, tras una pausa y cuando el juego no reconoce la canción
en el micrófono, por ejemplo si usas auriculares.

Cada móvil que se usa como micrófono recibe por wifi breves fragmentos estéreo de la
canción y filtra el sonido en el propio móvil. El audio del micrófono se queda ahí.
Como aún pueden oírse otros cantantes de la sala, acerca el micrófono a la boca.

### Medir el retardo

1. Elige con `1`–`6` al jugador cuyo micrófono quieres medir.
2. Sujeta el micrófono como si fueras a cantar y guarda silencio. No uses auriculares.
3. Pulsa `Intro`. Los altavoces emitirán doce tonos durante unos diez segundos.

El juego ajusta entonces el retardo de ese micrófono únicamente. `Intro` detiene una
medición en curso. Repite el proceso con cada micrófono. El juego guarda el retardo junto
con el dispositivo y el canal, así que el ajuste se conserva aunque otro jugador use el
micrófono.

Si el juego detecta muy pocos tonos, sube el volumen de los
[efectos de sonido](settings.md#efectos-de-sonido) o de los altavoces, o acércate a ellos.

<!-- id: Phones -->
## Móviles

Pulsa `F10` para mostrar el código QR. En la página de micrófonos o al preparar la partida,
usa **Y** o **Triángulo**. Conéctate a la misma red wifi que el ordenador, escanea el código,
escribe tu nombre e inicia sesión. Para cantar, activa el micrófono en el móvil. En la
[preparación de la competición](party.md#jugadores) puedes ver quién se ha unido y cubrir los
puestos libres. Para una velada de canciones a petición de los invitados, elige
[Open Mic](open-mic.md).

Los móviles del mismo modelo comparten el retardo guardado. El valor inicial es de 120 ms.
Puedes cambiarlo con los tonos de prueba descritos arriba. Durante la canción, cada móvil
mide su propio retardo de forma independiente.

Aquí puedes asignarle a alguien otro micrófono, incluso el móvil de otra persona. La
asignación se mantiene hasta que alguien la cambie. Todos los móviles siguen en la lista
y cada uno indica quién canta por él. Para recuperar tu móvil, toca **Sing with this phone**
(Cantar con este móvil) en él.

Un móvil que ya se ha usado como micrófono sigue en la lista y conserva su asignación,
incluso si se apaga o reinicias el juego. Hasta que vuelva a conectarse, la lista indica
qué falta. ¿Ya no lo necesitas? Haz clic en la cruz junto a él o pulsa `Supr` para quitar
el móvil del jugador seleccionado.

En [Open Mic](open-mic.md#empezar-automáticamente), las canciones pueden empezar automáticamente
cuando todos estén listos. Un móvil está listo en cuanto se activa su micrófono. Un
micrófono del ordenador solo está listo cuando ha captado una voz.

### Si un móvil se desconecta durante una canción

Si el juego deja de recibir datos de un móvil durante dos segundos, por ejemplo porque
alguien lo ha bloqueado, la canción se pausa y aparece el nombre de su dueño. Desbloquea
el móvil, abre la página si hace falta y elige **Continuar**. El juego nunca asigna otro
micrófono por su cuenta. Puedes elegir uno en **Ajustes** durante la pausa. Si sigues sin
el móvil, el resultado no cuenta para los récords ni las estadísticas. La canción no
volverá a pausarse por ese móvil hasta que se haya reconectado.

## Mensajes sobre los micrófonos

| Mensaje | Qué significa | Qué hacer |
|---|---|---|
| **Micrófono silenciado** | El dispositivo solo envía silencio. | Comprueba el interruptor del micrófono, el volumen de entrada y el permiso en los ajustes del sistema. |
| **El micrófono no funciona** | No se ha podido abrir el dispositivo o ha dejado de enviar sonido. | Vuelve a conectarlo o elige otro. El juego vuelve a intentarlo automáticamente. |
| **Micrófono del móvil apagado** | La página está abierta en el móvil, pero su micrófono está apagado. | Toca **Turn the microphone on** (Activar el micrófono) en el móvil. |
| **Móvil no conectado** | El móvil está bloqueado, se ha cerrado la página o se ha perdido la conexión wifi. | Desbloquea el móvil y vuelve a abrir la página. |

Estos mensajes desaparecen en cuanto funciona el micrófono. Si un micrófono **no ha
funcionado** durante una canción, el resultado de ese jugador no cuenta para los récords
ni las estadísticas.

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
