[English](README.md) | **Español**

# Factorio Discord Rich Presence

[![Descargas del mod](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fmods.factorio.com%2Fapi%2Fmods%2Fdiscord-rich-presence&query=%24.downloads_count&color=orange&label=descargas%20del%20mod)](https://mods.factorio.com/mod/discord-rich-presence)

Muestra en tu perfil de Discord a qué estás jugando en Factorio: el save, el planeta,
la investigación en curso, cuántas tecnologías llevas y el tiempo jugado de la partida.

## Por qué son dos piezas

El sandbox de Lua de Factorio no tiene sockets, ni HTTP, ni acceso al sistema de ficheros
fuera de `script-output`, y los desarrolladores han dicho que nunca lo tendrá porque
rompería el determinismo en multijugador. Así que:

- **El mod** recolecta el estado y lo escribe en `script-output/discord-rp/state.json`.
- **La aplicación** lee ese fichero y habla con el IPC de Discord.

## Requisitos

- Windows o Linux, y Factorio **2.0** o superior. Los mods de Factorio solo pueden
  apuntar a una versión mayor a la vez (sin rangos), así que cada publicación del mod
  en el Mod Portal va fijada a una; el propio Portal te sirve automáticamente la que
  corresponda a tu Factorio instalado.
- En Windows, si juegas a Factorio desde Steam, no hace falta nada más: el instalador
  lo detecta solo. El soporte en Linux es más nuevo y manual — ver
  [Instalación (Linux)](#instalación-linux) más abajo.

## Instalación (Windows)

1. Descarga el instalador (`FactorioDiscordRP-Setup-*.exe`) desde
   [Releases](https://github.com/enrik-0/factorio-discord-rich-presence/releases) y
   ejecútalo. Es un instalador sin firmar, así que Windows puede avisar con
   *"Windows protegió su PC"*: pulsa **Más información → Ejecutar de todas formas**.
2. Elige cómo juegas a Factorio:
   - **Con Steam, automático** (recomendado): el instalador pone las opciones de
     lanzamiento de Factorio por ti. La aplicación se abre al lanzar el juego y se cierra
     con él.
   - **Con Steam, manual**: el instalador te enseña la línea completa para pegarla tú
     mismo en Steam → Factorio → Propiedades → Opciones de lanzamiento.
   - **Sin Steam**: mira [Instalación sin Steam](#instalación-sin-steam).
3. Instala el mod «Discord Rich Presence» desde el
   [Mod Portal](https://mods.factorio.com/mod/discord-rich-presence) o desde el
   propio juego, en *Mods*. Sin él, la aplicación sigue funcionando en modo
   degradado: publica el save y el tiempo jugado, pero no el planeta ni la
   investigación.
4. Juega. Comprueba la tarjeta **desde otra cuenta de Discord**: tu propio perfil no
   la muestra completa.

Para desinstalarla, usa *Agregar o quitar programas*: también retira lo que haya
puesto en las opciones de lanzamiento de Steam, sin tocar el resto de tus opciones.

Dentro del juego, `/drp-debug` imprime los datos que está publicando el mod, para
contrastarlos con el árbol de tecnologías.

## Instalación sin Steam

Si juegas al Factorio que descargaste de factorio.com (instalador o zip portable),
ejecuta el mismo instalador y elige **Sin Steam**. No toca Steam: añade la aplicación al
inicio de Windows y la arranca en el momento, en la bandeja del sistema. A partir de ahí
la aplicación espera en silencio, publica mientras Factorio está abierto y limpia tu
tarjeta cuando lo cierras. Puedes desactivar «Iniciar con Windows» desde el menú de la
bandeja.

La aplicación encuentra sola la carpeta de datos de Factorio, se haya instalado como se
haya instalado:

- **Versión con instalador**: `%APPDATA%\Factorio`, como siempre.
- **Versión portable (zip)**: la aplicación lee la configuración del propio juego
  (`config-path.cfg` y `config.ini` junto a él, o la opción `--config` de la línea de
  comandos del juego), así que sigue los datos allá donde los hayas puesto, incluso en un
  pendrive. Vuelve a mirar cada vez que arranca el juego.
- Para forzar una carpeta, pon `factorio_data_dir` en `config.toml`; manda sobre todo lo
  demás.

`factorio-discord-rp --check` muestra qué carpeta ha encontrado y por qué. Instala el mod
como siempre: en una instalación portable, ponlo en la carpeta `mods` del propio juego (o
instálalo desde el menú *Mods* del juego).

## Instalación (Linux)

El soporte en Linux es más nuevo y manual que en Windows: no hay instalador, ni
configuración automática de Steam, ni icono en la bandeja del sistema todavía — la
aplicación simplemente corre en segundo plano y deja el registro en un fichero.

1. Descarga `factorio-discord-rp-linux-x86_64-*.tar.gz` desde
   [Releases](https://github.com/enrik-0/factorio-discord-rich-presence/releases) y
   descomprímelo en un sitio permanente. Asegúrate de que el binario tiene permiso de
   ejecución (`chmod +x factorio-discord-rp`).
2. En Steam → Factorio → Propiedades → Opciones de lanzamiento, añade:
   ```
   "/ruta/a/factorio-discord-rp" %command%
   ```
   (con la ruta real de donde lo hayas descomprimido). La aplicación arranca Factorio,
   publica mientras siga abierto y se cierra sola poco después de que lo cierres.
3. Instala el mod «Discord Rich Presence», igual que arriba — desde el
   [Mod Portal](https://mods.factorio.com/mod/discord-rich-presence) o desde el propio
   juego.
4. Juega. Comprueba la tarjeta **desde otra cuenta de Discord**.

No hace falta configurar ningún Application ID para el uso normal, igual que en
Windows. Para dejar de usarla, basta con quitar esa línea de las opciones de
lanzamiento y borrar el binario — no queda nada más instalado en ningún sitio.

`factorio-discord-rp --check` desde una terminal informa de lo que encuentra (rutas,
Application ID) sin tocar Discord; el registro queda en
`~/.local/share/factorio-discord-rp/factorio-discord-rp.log`.

## Ajustes del mod

**Tú eliges qué se ve, desde dentro del juego.** El fichero de estado nunca sale de
tu equipo, así que elegir qué se muestra es también el control de privacidad: lo
único que ven los demás es la tarjeta de Discord.

Cada campo tiene un hueco fijo, indicado en la descripción de su ajuste. Así ninguna
casilla puede activarse sin que aparezca nada.

| Ajuste | Hueco | Por defecto |
|---|---|---|
| Nombre de la partida | línea 1 | sí |
| Planeta | línea 1 | sí |
| Nombre de la plataforma espacial | línea 1 | sí |
| Modpack principal | línea 1 | no |
| Investigación en curso | línea 2 | sí |
| Ciencia por minuto (SPM) | línea 2 | siempre, oculto mientras sea cero |
| Contador de tecnologías | al pasar el ratón | sí |
| Factor de evolución | al pasar el ratón | no |
| Cohetes lanzados | al pasar el ratón | sí, oculto mientras sean 0 |
| Número de mods | al pasar el ratón | no |
| Un jugador / multijugador | al pasar el ratón | sí |
| Mi nombre de jugador | al pasar el ratón | no |
| Dirección del servidor | al pasar el ratón | **no** |
| Botón «Get the mod» | bajo la tarjeta | sí |
| Cronómetro | — | tiempo de la partida |

Los ajustes son **por jugador**, así que en multijugador cada uno decide lo suyo.
El intervalo de escritura es global, porque el temporizador es único para toda la
partida.

Si un hueco se pasa de los 128 caracteres de Discord, se caen los campos de menor
prioridad en vez de cortar a mitad de palabra.

### Modo avanzado: plantillas

Si prefieres decidir tú el reparto, define una sección `[templates]` en
`config.toml`. Entonces mandan las plantillas y se ignoran las casillas del mod
— no pueden ser autoridad las dos a la vez. Ver `app/config.example.toml`.

## Privacidad

La dirección del servidor lleva **doble llave**: hay que activarla en los ajustes
del mod *y* en `config.toml`. Es el único campo que expone algo de fuera de la
partida, así que la aplicación mantiene un veto por encima del mod.

El resto se controla desde los ajustes del mod, dentro del juego.

**Comprobación de actualizaciones.** Una vez al día la aplicación pregunta a GitHub
(`api.github.com`) si hay una versión nueva y, si la hay, lo avisa en el menú del icono de
la bandeja (y en el registro). No se envía nada sobre ti ni sobre tu partida: es una simple
petición de la lista de versiones publicadas. Se desactiva con `check_updates = false` en
`config.toml`.

## Licencia

[MIT](LICENSE)
