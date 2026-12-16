# RusTTS (Discord TTS Bot)

Bot de Discord Text-to-Speech (TTS) ultraligero en Rust, optimizado para servidores Debian con poca memoria RAM (< 25 MB en ejecución) y sin bases de datos externas.

## Requisitos del sistema (Debian / Ubuntu)

Instala las dependencias nativas necesarias para el procesamiento de audio y TLS:

```bash
sudo apt update
sudo apt install -y ffmpeg libopus0 ca-certificates pkg-config libopus-dev build-essential
```

*(En producción, solo necesitas `ffmpeg`, `libopus0` y `ca-certificates`).*

## Configuración

1. Copia `.env.example` a `.env` y coloca tu token de Discord:
   ```bash
   cp .env.example .env
   ```
2. En el Discord Developer Portal, habilita los intents privilegiados **Server Members Intent** (opcional, para leer apodos) y **Message Content Intent**.

## Compilación y ejecución

### Compilación directa (en el mismo servidor Debian)

```bash
cargo build --release
./target/release/RusTTS
```

### Compilar desde otra distro Linux más reciente hacia Debian (`glibc`)

Si compilas el binario en tu computadora personal con una distribución Linux más reciente (por ejemplo, distros *rolling release* basadas en Arch o Fedora con una versión más nueva de `glibc`) y luego lo subes a un servidor Debian estable (como Debian 12 Bookworm, que usa `glibc 2.36`), es común que el binario falle al ejecutarse en el servidor por incompatibilidad de versión de `GLIBC`.

Para evitarlo, puedes usar [`cargo-zigbuild`](https://github.com/rust-cross/cargo-zigbuild) indicando explícitamente la versión de `glibc` de tu servidor Debian (por ejemplo `2.36`):

```bash
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.36
./target/x86_64-unknown-linux-gnu/release/RusTTS
```

## Comandos (Slash Commands)

- `/conectar [canal_voz]` — Conecta el bot al canal de voz y vincula el chat de texto (y el chat integrado del canal de voz) para lectura automática.
- `/desconectar` — Desconecta el bot, limpia la cola y detiene la lectura automática.
- `/voz <nombre>` — Selecciona tu voz preferida (`Dalia`, `Jorge`, `Alvaro`, `Elvira`, `Alonso`, `Paloma`, `Ryan`, `Jenny`, `google`).
- `/decir <texto>` — Lee un texto directamente en el canal de voz (sin mencionar quién lo envió).

> **Nota:** Una vez conectado con `/conectar`, **no es necesario usar `/decir`** para que el bot hable. Cualquier mensaje que escribas en el chat vinculado o en el chat del canal de voz se leerá automáticamente (y si escribe el mismo usuario seguido, omitirá repetir su nombre durante 10 minutos).
