# Discord TTS Bot (Rust)

Bot de Discord Text-to-Speech (TTS) ultraligero optimizado para servidores Debian con poca memoria RAM (< 25 MB en ejecución), sin bases de datos externas.

## Requisitos del sistema (Debian / Ubuntu)

Instala las dependencias nativas necesarias para el procesamiento de audio de `songbird` y TLS:

```bash
sudo apt update
sudo apt install -y ffmpeg libopus0 ca-certificates pkg-config libopus-dev build-essential
```

*(En ejecución en producción, solo necesitas `ffmpeg`, `libopus0` y `ca-certificates`).*

## Configuración

1. Copia `.env.example` a `.env` y coloca tu token de Discord:
   ```bash
   cp .env.example .env
   ```
2. Asegúrate de habilitar los intents privilegiados **Server Members Intent** (opcional para apodos) y **Message Content Intent** en el Discord Developer Portal.

## Compilación y ejecución

```bash
cargo build --release
./target/release/discord-tts-bot
```

## Comandos (Slash Commands)

- `/conectar [canal_voz]` — Conecta el bot al canal de voz y vincula el chat para lectura automática.
- `/desconectar` — Desconecta el bot, limpia la cola y detiene la lectura automática.
- `/voz <nombre>` — Selecciona tu voz preferida (`Mia`, `Enrique`, `Conchita`, `Miguel`, `Penelope`, `Brian`, `Joanna`, `google`).
- `/decir <texto>` — Lee un texto directamente en el canal de voz.
