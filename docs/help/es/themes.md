# Temas y Canti

Al cambiar el tema, cambian los colores del juego y el accesorio que lleva Canti.
Elige uno en **Ajustes → General → Tema**.

Dracanto incluye siete temas. Puedes elegir **Starlight**, **Aurora**, **Afterglow**, **Warm Sand**,
**Sage**, **Midnight** o **Retro Blue**. Retro Blue tiene un fondo propio con una franja de estrellas
en la parte inferior, un guiño a los juegos de karaoke de los años 2000.

## Crea tu propio tema

Un tema es una carpeta que contiene el archivo `base.yaml`. El nombre de la carpeta es el del tema.

1. Crea una carpeta llamada `Themes` en la [carpeta de datos](data.md#dónde-están-los-datos). En Windows
   y Linux también puedes crearla junto al programa.
2. Dentro de ella, crea una carpeta para tu tema, por ejemplo `my_theme`.
3. En esa carpeta, crea el archivo `base.yaml`.
4. Reinicia el juego. Ya puedes elegir tu tema en los ajustes.

```yaml
BG: "#101820"
SURFACE: "#1B2733"
TEXT: "#F5F1E8"
ACCENT: "#FF7A59"
GOLD: "#FFC857"
```

- Escribe los colores en formato `#RRGGBB` o `#RGB`.
- Si omites algún color, el juego usa el de Warm Sand. Si la carpeta se llama igual que un tema
  incluido en el juego, como `aurora`, toma los colores de ese tema.
- Para cambiar solo los colores de una pantalla, añade un segundo archivo con la extensión `.yaml`.
  Según la pantalla, llámalo `splash`, `main_menu`, `settings`, `player_select`, `song_select`,
  `gameplay`, `results`, `stats`, `editor` o `pitch_test`.
- El juego ignora las líneas con errores y las indica en el terminal.

| Colores | Uso |
|---|---|
| `BG`, `SURFACE`, `SURFACE_SOFT` | Fondo y superficies |
| `PANEL`, `PANEL_SOFT`, `PANEL_BORDER`, `BORDER` | Tarjetas y bordes |
| `TEXT`, `TEXT_DIM`, `TEXT_MUTED` | Texto de mayor a menor intensidad |
| `ACCENT`, `ACCENT_2`, `ACCENT_HOT` | Selección y elementos destacados |
| `SUCCESS`, `GOLD`, `DANGER`, `INFO` | Mensajes, notas doradas y estrellas |
| `SCRIM`, `ON_SCRIM` | Capa oscura sobre los vídeos y texto superpuesto |
| `LYRICS_NEXT` | Siguiente línea de la letra |
| `CANTI_GLOW` | Resplandor alrededor de Canti |

Si omites alguno de estos cinco colores, toma el valor de otro. `PANEL` usa `SURFACE`,
`PANEL_SOFT` usa `SURFACE_SOFT`, `BORDER` usa `PANEL_BORDER`, `SUCCESS` usa `ACCENT_2`
y `CANTI_GLOW` usa `ACCENT`.

## Canti

Canti es el dragón de peluche que presenta el juego. Canta durante las vistas previas,
salta cuando encadenas aciertos y hace una reverencia al final de la canción.
Si pasa un rato sin que ocurra nada, se echa una siesta.

¿Prefieres cantar sin él? Ve a **Ajustes → General → Canti**. Te preguntará si quieres que se vaya.

- **¡Quédate!** deja a Canti contigo.
- **Solo al cantar** lo oculta desde la cuenta atrás hasta el final de la canción.
- **Del todo** lo oculta en todo el juego salvo en **Conoce a Canti**.

<!-- id: MeetCanti -->
## Conoce a Canti

En **Ajustes → General → Conoce a Canti** puedes ver sus 18 animaciones, girarlo, acercarlo y
verlo a cámara lenta. Si eliges **Reducido** en **Movimiento**, Canti se queda quieto.

---

*Esta página se ha escrito con IA. Consulta [Creado con IA](about.md#creado-con-ia).*
