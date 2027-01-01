# Solución de problemas

## El juego no muestra canciones

En la selección de canciones verás en qué carpeta ha buscado el juego. Comprueba que tus canciones
estén ahí y pulsa `Ctrl+R` (`Cmd+R` en Mac). También puedes añadir la carpeta correcta en
**Ajustes → Selección de canciones → Carpetas de canciones**.
Consulta las carpetas habituales en [Canciones](songs.md#la-colección-de-canciones).

## Falta una canción

Puede que haya un error en el archivo de texto o en el de audio, o que la canción tenga más de dos voces.
En **Ajustes → Selección de canciones → Canciones omitidas** verás el archivo y el motivo.
También puedes verlo si inicias el juego desde un terminal.

En Mac, ejecuta este comando.

```sh
/Applications/Dracanto.app/Contents/MacOS/Dracanto
```

En Windows, ejecuta este comando desde la carpeta del juego. Los mensajes se guardan en `log.txt`.

```bat
Dracanto.exe 2> log.txt
```

## El juego no me oye

Busca el [mensaje del micrófono](microphones.md#mensajes-sobre-los-micrófonos) y revisa los ajustes de tu sistema.

- **macOS**. En **Ajustes del Sistema → Privacidad y seguridad → Micrófono**, permite el acceso a Dracanto.
  En **Sonido → Entrada**, comprueba que se mueva el indicador de nivel. Si iniciaste el juego desde
  un terminal, dale permiso también al terminal.
- **Windows**. En **Configuración → Privacidad y seguridad → Micrófono**, permite el acceso a las aplicaciones de escritorio.
- **Linux**. Comprueba que la entrada no esté silenciada en los ajustes de sonido.

## Mi voz se asigna a otro jugador

Si conectas dos micrófonos al mismo dispositivo, cada uno usa un canal.
Intercámbialos en **Ajustes → Micrófonos → Asignar y probar micrófonos**.

## Los altavoces suman puntos

El micrófono capta la canción. Orienta los altavoces en otra dirección o sube el
[umbral de ruido](settings.md#umbral-de-ruido). Si has subido la [amplificación del micro](settings.md#amplificación-del-micro),
bájala.

## Mi voz aparece con retraso

[Mide el retardo del micro](microphones.md#medir-el-retardo) o auméntalo.
Si es la imagen la que llega tarde, como ocurre en algunos televisores, ajusta el
[desfase de imagen](settings.md#desfase-de-imagen).

## El móvil no encuentra el juego

- Conecta el ordenador y el móvil a la misma red wifi. Las redes de invitados suelen aislar los dispositivos.
- Comprueba que el cortafuegos del ordenador permita las conexiones a Dracanto.
- El juego firma su propio certificado local. Si ves un aviso, comprueba que la dirección coincida con la del código QR que acabas de escanear.
- Si no llega sonido del móvil, recarga la página y permite que el navegador use el micrófono.
- Si el ordenador ha cambiado de red, escanea el nuevo código QR. Se conservan los nombres y las peticiones.

Si el móvil se desconecta mientras cantas, consulta [Qué pasa si se desconecta un móvil durante la canción](microphones.md#si-un-móvil-se-desconecta-durante-una-canción).

## La cámara no muestra ninguna imagen

Consulta los permisos que necesita tu sistema en [Cámara y grabaciones](camera-and-recording.md#si-no-aparece-la-imagen).

## El mando no responde

- Activa **Ajustes → Mando → Usar mandos**.
- Pon la ventana del juego en primer plano. En el [editor de canciones](editor.md), pulsa **View** o **Share/Create** para ver las acciones.
- En Linux, tu usuario necesita acceso a los dispositivos de entrada. Si inicias el juego desde un terminal, verás qué mandos detecta.

Si confirmas con el botón equivocado, activa
[Intercambiar confirmar y volver](settings.md#intercambiar-confirmar-y-volver).

## Los vídeos van a saltos

- Reduce el número de [vídeos en collage](settings.md#vídeos-en-collage) o elige la animación como
  [fondo](settings.md#fondo).
- Si los vídeos parpadean o se quedan en negro, desactiva
  [Decodificar vídeo por hardware](settings.md#decodificar-vídeo-por-hardware).
- Inicia el juego con `RSING_VIDEO_HWACCEL=none` para comprobar si la causa es el controlador gráfico.
  Consulta [Variables de entorno](data.md#variables-de-entorno).

## No se puede guardar un resultado

Comprueba que haya espacio libre en el disco y pulsa `F5`.

## No se guardan los ajustes o las playlists

Comprueba que haya espacio libre en el disco y que puedas escribir en la [carpeta de datos](data.md#dónde-están-los-datos).
Hasta que lo soluciones, perderás los cambios al salir del juego.

## El juego ha restablecido los ajustes dañados

El archivo anterior se conserva como `settings.json.bak` en la [carpeta de datos](data.md#dónde-están-los-datos).
Los atajos dañados del editor se guardan en `editor-shortcuts.json.bak` y las playlists dañadas en
`playlists.json.bak`.

## Quiero empezar de cero

Cierra el juego y cambia el nombre de la carpeta de datos. El juego creará otra.

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
