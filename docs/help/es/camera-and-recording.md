# Cámara y grabaciones

## Veros detrás de las notas

Pulsa `W` para encender o apagar la cámara mientras cantas. Su imagen ocupa toda la pantalla
detrás de las notas y sustituye al vídeo de la canción. La elección se mantiene hasta que
termina la canción o el medley.

El juego solo enciende la cámara automáticamente si activas
[Mostrar si no hay vídeo](settings.md#mostrar-si-no-hay-vídeo). No guarda las imágenes ni las
envía a ningún sitio. Solo aparecen en las capturas de pantalla (`F12`). La cámara no influye
en la puntuación.

En los [ajustes](settings.md#cámara) puedes elegir la cámara, la resolución y si quieres ver
la imagen en espejo.

## Si no aparece la imagen

El juego indica el problema debajo del título. Quizá tengas que dar permiso para usar la
cámara en tu sistema.

- **macOS** te pide permiso la primera vez. Después puedes cambiarlo en **Ajustes del Sistema →
  Privacidad y seguridad → Cámara**.
- **Windows** requiere que permitas el acceso a las aplicaciones de escritorio en
  **Configuración → Privacidad y seguridad → Cámara**. Windows N necesita el Media Feature Pack de Microsoft.
- **Linux** requiere que tu usuario tenga acceso a `/dev/video*`, normalmente a través del grupo `video`.

Algunas cámaras solo admiten un programa a la vez. Cierra el otro programa y vuelve a pulsar `W`.

## Grabar las voces

Activa **Ajustes → Micrófonos → Grabar las voces** para que el juego guarde lo que canta cada
persona. Durante la grabación aparecen un punto rojo y el mensaje **Grabando las voces**.

- Cada cantante tiene su propio archivo WAV sin la música. Todos los archivos de una ronda
  empiezan al principio de la canción y quedan sincronizados. Las pausas se omiten.
- Quien canta con un [móvil](open-mic.md#cantar) no tiene archivo porque su voz se queda en el móvil.
- Los archivos solo se conservan si cantáis la canción hasta el final. Los medleys no se graban.
- En los resultados, pulsa `V` para escuchar las voces junto con la canción. Vuelve a pulsarla para parar.
- Si no se pueden guardar las voces, el juego te avisa al terminar la canción.

Las grabaciones se guardan en la carpeta `Dracanto` de tu carpeta de música o en la
[carpeta que hayas elegido](settings.md#carpeta-de-imágenes-y-registros) para las imágenes y los registros.
Cada ronda tiene una carpeta con la fecha, la hora, el artista y el título. El juego nunca
borra las grabaciones terminadas.

> En un Mac, la carpeta Dracanto puede ser la misma que contiene tus [canciones](songs.md#la-colección-de-canciones).
> Las carpetas de grabaciones no contienen un archivo de texto con notas, así que no aparecen en la lista de canciones.

## Capturas de pantalla

Pulsa `F12` o `Impr Pant` para guardar lo que ves en pantalla en un archivo PNG. En un portátil
quizá necesites `Fn+F12`. Windows a veces se reserva la tecla `Impr Pant`.

El archivo tiene un nombre como `Dracanto 2026-12-27 20.15.30.png` y se guarda en la carpeta
`Dracanto` de tu carpeta de imágenes. Puedes elegir [otra carpeta](settings.md#carpeta-de-imágenes-y-registros).

## Un resumen de la velada

Si activas **Ajustes → Avanzado → Registro de la sesión**, el juego crea un archivo de texto
con una línea por cada canción terminada. Incluye la hora, el modo, la canción y el nombre de
cada cantante con su puntuación y dificultad. El archivo tiene un nombre como
`Session 2026-12-27 20.15.30.txt` y se guarda en la misma carpeta que las capturas. En Challenge
y en Equipos figuran los puntos que cuentan para la ronda. En Canto en equipo aparece el equipo entero.

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
