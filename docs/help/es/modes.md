# Todos los modos

Un modo fija las reglas de una ronda. En [Equipos](party.md) hay 19 modos seleccionados al principio
y en un [Challenge](challenge.md), ninguno. Sin modos, todas las rondas son duelos normales.

Hay 39 modos. Se sortean al principio y cada modo seleccionado sale una vez antes de que se repita
alguno. En la pantalla de la ronda ves el nombre del modo y su regla.

## Elegir los modos

Al preparar una competición, abre **Opciones → Elegir modos**. En **Ajustes → Party** encontrarás
**Modos de un Challenge** y **Modos para Equipos**. Cada uno tiene su propia selección y el título
de la página te indica cuál estás cambiando.

![Los 39 modos en siete grupos, con 19 seleccionados para Equipos](pictures/modes.jpg)

| Tecla | Efecto |
|---|---|
| Flechas, `Tab` | Elegir un modo |
| `Intro` o `Espacio` | Activar o desactivar el modo |
| `Esc` | Volver |

- **Selección estándar** activa 19 modos. Son Duelo, A ciegas, Sin marcador, A ciegas en cabeza,
  Carrera a 5000, A ciegas hasta 5000, Hasta 5000 sin marcador, 500 de ventaja, 1000 de ventaja,
  Afinación perfecta, Battle Lines, Sin música y los siete medleys.
- **Seleccionar todo** activa los 39 modos.
- **Deseleccionar todo** los desactiva todos. Así, cada ronda es un duelo normal.

## Qué modos pueden salir

El juego descarta los modos que no se pueden jugar.

- **Canto en equipo** requiere al menos dos personas en un mismo equipo. Está disponible en
  [Equipos](party.md), [Liga](challenge.md) y [Tres en raya](party.md#tres-en-raya).
- **Regulador** requiere una clasificación. No está disponible en Tres en raya ni en Torneo.
- **Los medleys** requieren cinco canciones con un fragmento adecuado. Si activas
  [Solo canciones con medley definido](settings.md#solo-canciones-con-medley-definido), el archivo de la canción
  debe indicar el fragmento. Si hay menos de cinco, los medleys aparecen en gris con un candado en la lista
  y no puedes seleccionarlos. En cuanto haya suficientes canciones, vuelve a aplicarse tu selección anterior.
  Si alguna no se puede reproducir y no hay otra que la sustituya, el medley será más corto.
- **Bono de comodín** requiere al menos cuatro comodines.

## Quién gana

Lo decide la regla del modo. Si varias personas la cumplen por igual, comparten la victoria. Si nadie
la cumple, nadie suma puntos. Con **Ajustes → Party → Quién gana una ronda → Puntuación más alta**,
siempre gana la puntuación más alta.

<!-- id: SongRecords -->
## Récords por canción

Solo puedes batir el récord de una canción en estos doce modos.

- **Duelo**, **A ciegas**, **Sin marcador**, **A ciegas y sin marcador** y **A ciegas en cabeza**
- **5000 en secreto**, **Mínimo 3500**, **Mínimo 5000**, **Mínimo 7500** y **Llega a 7000**
- **Ganar por 500** y **Fichas de mil**

A los doce se les aplican las [reglas de las estadísticas de canciones](statistics.md#qué-cuenta-y-cómo).
En los demás modos la ronda cuenta para la competición y no hay Top 8. Si un modo puede terminar
la canción antes de tiempo, esto se aplica incluso cuando cantas la canción entera.

## Duelo

| Modo | Regla |
|---|---|
| **Duelo** | Gana la puntuación más alta. |
| **A ciegas** | No ves las notas. Gana la puntuación más alta. |
| **Sin marcador** | No ves los puntos hasta el final. Gana la puntuación más alta. |
| **A ciegas y sin marcador** | No ves ni las notas ni los puntos. Gana la puntuación más alta. |
| **A ciegas en cabeza** | Unas manchas de tinta en movimiento tapan casi todas las notas de quien va en cabeza y solo las suyas. Gana la puntuación más alta. |

En **A ciegas en cabeza** cada cantante tiene su propia partitura, sea cual sea el ajuste de
[Partitura](settings.md#partitura). La tinta aparece y desaparece al final de cada frase.
Si hay empate en cabeza, nadie tiene manchas. Todos siguen viendo la letra.

## Meta

| Modo | Regla |
|---|---|
| **Carrera a 5000** | Gana quien llegue primero a 5000 puntos y la canción termina. |
| **A ciegas hasta 5000** | Lo mismo, sin ver las notas. |
| **Hasta 5000 sin marcador** | Lo mismo, sin ver los puntos. |
| **5000 en secreto** | No ves los puntos y cantas toda la canción. Ganan todos los que tengan 5000 puntos o más. |
| **Mínimo 3500** | Gana la puntuación más alta, pero solo a partir de 3500 puntos. |
| **Mínimo 5000** | Gana la puntuación más alta, pero solo a partir de 5000 puntos. |
| **Mínimo 7500** | Gana la puntuación más alta, pero solo a partir de 7500 puntos. |
| **Llega a 7000** | Ganan todos los que tengan 7000 puntos o más. |
| **Máximo 3000** | No ves las notas. Gana la puntuación más alta que no supere los 3000 puntos. Si te pasas, pierdes. Con 0 puntos no puedes ganar. |

## Ventaja

| Modo | Regla |
|---|---|
| **500 de ventaja** | La canción termina cuando alguien tiene 500 puntos de ventaja. Si no, gana la puntuación más alta. |
| **1000 de ventaja** | Lo mismo con 1000 puntos. |
| **2000 de ventaja** | Lo mismo con 2000 puntos. |
| **3000 de ventaja** | Lo mismo con 3000 puntos. |
| **Ganar por 500** | Solo ganas si al final de la canción tienes 500 puntos de ventaja. |
| **1000 de desventaja** | Quien vaya más de 1000 puntos por detrás queda fuera. La canción termina cuando solo queda una persona. |

## Barra

En estos modos cada cantante tiene una barra de 0 a 99. Se mueve al final de cada frase. Si cantas
una frase perfecta, sube 14. Si fallas toda la frase, baja 26. Si aciertas unos dos tercios de la frase,
la barra se mantiene. Empieza en 50.

| Modo | Regla |
|---|---|
| **Afinación perfecta** | Cada vez que llenas la barra, sumas un acierto, suena una campana y la barra vuelve a 0. Gana quien tenga más aciertos. Cada acierto vale 1000 puntos, hasta un máximo de 10 000. |
| **Battle Lines** | Mantén la barra por encima de la marca o quedarás fuera. La marca empieza en 20, sube a 50 al pasar dos quintos de las frases y a 75 al pasar dos tercios. La canción termina cuando solo queda una persona. Ganan todos los que sigan en juego al final. |
| **Bono de frase** | La canción termina al alcanzar una puntuación secreta de entre 4000 y 8000 puntos. Gana quien tenga la barra más llena. |
| **Puntos de frase** | Los puntos nuevos cuentan en proporción a lo llena que esté tu barra. Gana la puntuación más alta. |

## Equilibrio

En estos modos gana la puntuación más alta, pero una misma nota puede valer más puntos para unos que para otros.

| Modo | Regla |
|---|---|
| **Hándicap 5000** | Quien llegue primero a 5000 puntos recibe un 10 % menos a partir de ese momento. |
| **Hándicap 1000** | Quien consiga 1000 puntos de ventaja recibe un 10 % menos a partir de ese momento. |
| **Regulador** | De los cantantes de la ronda, quien vaya en último lugar en la clasificación recibe un 10 % más si no comparte ese puesto. |
| **Bono de comodín** | Si te quedan cuatro comodines o más, recibes un 5 % más. En un Challenge solo puede recibirlo quien sortea la canción. |

## Especiales

| Modo | Regla |
|---|---|
| **Fichas de mil** | Quien llegue primero a cada nuevo millar de puntos recibe una ficha. Gana quien tenga más fichas. |
| **Intercambio de puntos** | Cada 12 a 40 segundos se intercambian dos puntuaciones. Gana la puntuación más alta. |
| **Canto en equipo** | Pasa el micrófono a la siguiente persona de tu equipo cuando te avise el juego. Será después de entre 2 y 7 frases, según la duración de la canción y el tamaño del equipo. El siguiente nombre aparece dos frases antes. Gana la puntuación más alta. |
| **Sin música** | De vez en cuando se silencia la canción durante una frase y tú sigues cantando. Gana la puntuación más alta. |

En **Sin música** también se silencian la voz original y los [clics](settings.md#clics). Las notas, la letra
y el vídeo siguen adelante. Siempre suena la primera frase y también la que sigue a una frase silenciada.
En los [ajustes](settings.md#sin-música-probabilidad-por-línea) eliges la probabilidad de que se silencie una frase.

## Medley

Sorteas cinco canciones seguidas y cantas un fragmento de cada una. En los dos modos sorpresa solo sorteas
la primera. Estos sorteos son gratis. Después puedes gastar un comodín para cambiar la última canción.
En un Challenge no puedes elegir género, año ni otros filtros en estas rondas. Gana la media más alta.

| Modo | Regla |
|---|---|
| **Medley** | Lo ves todo. |
| **Medley a ciegas** | No ves las notas. |
| **Medley a ciegas en cabeza** | La tinta tapa las notas de quien va en cabeza en el conjunto del medley hasta ese momento. |
| **Medley sin marcador** | No ves los puntos. |
| **Medley sin música** | De vez en cuando se silencia la canción durante una frase. |
| **Medley sorpresa** | Solo sabes cuál es la primera canción. |
| **Medley sorpresa a ciegas** | Solo sabes cuál es la primera canción y no ves las notas. |

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
