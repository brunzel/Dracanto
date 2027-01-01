# Challenge

Elige **Party → Challenge** y decide cómo queréis jugar.

- **Todos contra todos** admite de 2 a 24 personas. Cada cantante suma sus propios puntos.
- **Liga** admite de 2 a 8 equipos y hasta 24 personas en total. En cada ronda canta una persona
  por cada equipo que participa y suma puntos para su equipo. En [Equipos](party.md) todos los
  equipos cantan en todas las rondas.

Los jugadores aparecen debajo del nombre de su equipo. **Equipo 1: 3** indica que el primer equipo
tiene tres jugadores. Usa **−** y **+** para cambiar el tamaño del equipo. Elige a un jugador para
asignarle un [perfil](players.md). Selecciona el lápiz para
[cambiar el nombre del equipo](party.md#preparar-los-equipos). El juego recuerda el nombre para la próxima liga.

## Cómo se juega

![Una liga con ocho jugadores en tres equipos](pictures/party-league.jpg)

Elige **Micrófonos** para comprobar y asignar las entradas antes de decidir cuántas personas cantan a la vez.

Ajusta primero **Total de participantes** o, en Liga, **Total de equipos**. A continuación, ajusta **Cantan a la vez**.
El límite depende del número de participantes o equipos y de los micrófonos disponibles. Si juegan cinco personas
y cantan tres a la vez, dos descansan en cada ronda. Pulsa `F10` o **Y/Triángulo** para
[entrar con el móvil](party.md#entra-con-tu-móvil). **LT/L2** abre los ajustes de los micrófonos.
Al elegir canción, **RT/R2** muestra la clasificación.

1. Si cantan de 2 a 6 personas por ronda, usa **Canciones por persona** o **Canciones por equipo** para
   que todos tengan el mismo número de turnos. También puedes fijar de 1 a 99 rondas y ver cuántas canciones
   le tocan a cada persona. Con un máximo de nueve jugadores individuales y dos micrófonos, cada pareja
   suele enfrentarse dos veces. Si falta un micrófono, conecta móviles con `F10` o sigue con menos cantantes.
2. **Elige categoría y filtro**. Deja **Todas las canciones** o elige con `←` y `→` una categoría como
   género, idioma o [playlist](playlists.md). Si aparece un segundo campo, pulsa `↓` y elige una opción
   con `←` o `→`. Confirma con `Intro`.
3. **Elegir canción**. Pulsa `↑` para cambiar el filtro o `Intro` para sortear una canción.
   Con `R` la sorteas directamente con el filtro actual. El sorteo bloquea el filtro hasta la ronda siguiente,
   aunque uses un comodín.
4. Pulsa `Intro` para empezar la canción. El primer nombre corresponde al micrófono del jugador 1 y el segundo,
   al del jugador 2. Canta y comprueba la nota, la curva de tono y la barra de volumen que aparecen
   bajo tu nombre. También funcionan con un [móvil](microphones.md#móviles). Corrige las asignaciones en **Micrófonos**.
5. Elige **Clasificación** para ver los puntos. La música sigue sonando.
   Pulsa `Esc` para volver a la selección de canciones. Desde allí, `Esc` guarda la partida y vuelve
   al menú Party. Después de cada canción ves primero los [resultados de la ronda](scoring.md#resultados-de-party).
   Ve a **Clasificación** y elige **Siguiente ronda** para seguir.

![Una ronda de un Challenge con dos cantantes y la canción que ha salido en el sorteo](pictures/challenge-round.jpg)

## Comodines

El primer cantante o equipo de la ronda elige la canción y recibe los comodines de esa ronda.
Os turnáis para hacerlo. En el encabezado, junto al nombre de la persona o el equipo, ves cuántos
comodines quedan. En los [ajustes](settings.md#comodines-por-ronda) eliges con cuántos empieza cada ronda,
normalmente cinco. En **Todos contra todos** y **Liga**, las rondas de medley no tienen comodines.

Pulsa `J` o `R` para gastar un comodín y sortear otra canción con el mismo filtro.

<!-- id: ContestOptions -->
## Opciones

Abre **Opciones** antes de la primera ronda. En **Todos contra todos** también puedes abrirlas con `O`.
En Liga, la opción **Cantantes** permite que los equipos elijan quién canta después del sorteo.

- **Elegir modos** te permite decidir qué [modos](modes.md) con reglas propias pueden salir.
  Al principio no hay ninguno seleccionado y todas las rondas son duelos normales. [Equipos](party.md)
  tiene su propia selección.
- **Canciones** te permite usar todas las canciones, una carpeta o una [playlist](playlists.md).
  Si eliges una carpeta o una playlist, ya no tienes que elegir el origen de las canciones en cada ronda.
  El juego recuerda tu elección.
- **Dificultad** fija el mismo nivel para todos.
- **Hándicap** reduce los puntos de quienes hayan cantado mejor en las últimas 10 canciones.
  Hacen falta cuatro resultados de cada cantante de la ronda.

En los [ajustes](settings.md#party) también puedes sortear las parejas, hacer que cuenten las rondas
interrumpidas y decidir cómo se determina quién gana cada ronda.

## Reglas

- Se compara a cada pareja por separado. Una victoria vale 2 puntos y un empate, 1. Si la diferencia es de
  menos de 50 puntos, hay empate. Con 5000 frente a 4960 empatáis, con 5000 frente a 4950 no.
  Cuando cuentan los aciertos, las fichas o la barra, basta una unidad de ventaja para ganar. Si nadie
  cumple la regla del modo, nadie suma puntos.
- En caso de empate a puntos, decide la diferencia entre las puntuaciones de las canciones. Si también
  es igual, los jugadores comparten el puesto.
- Todos cantan siempre con la misma dificultad. Pulsa `D` para cambiarla durante la canción.
  `N` y `L` no tienen efecto porque el modo determina lo que ves.
- Las canciones que cantáis no vuelven a salir en el resto de la competición. Las que saltáis con un comodín
  quedan fuera hasta la siguiente ronda. Si no hay otra canción, conserváis la canción y el comodín.
- Si sales antes de que termine la canción, la ronda conserva los cantantes, la canción y los comodines,
  salvo que hayas configurado el juego para que esa ronda cuente.
- Si una canción no se puede reproducir, puedes volver a sortear gratis.
- Nunca se sortean duetos. Con dos voces distintas, la competición no sería justa.

Las rondas terminadas cuentan para las [estadísticas](statistics.md). De una ronda de medley solo
se guarda el resultado, sin las canciones. Con puntuaciones de 5000, 4960 y 4920 se suman 3, 2 y 1 punto
en la clasificación, respectivamente.
[Cambiar de cantantes o continuar otro día](party.md#jugadores).

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
