# LumaBar 1.2.29 — clon funcional y auditoría forense

> Reconstrucción funcional del dock **LumaBar** para Windows 11 a partir de la
> extracción forense de `lumabar-1.2.29-64-bit.msi`.
> Backend reimplementado en Rust/Tauri sin las capacidades invasivas del
> original. **Sin datos inventados: todo widget lee una fuente real o se declara
> vacío.**

> [!WARNING]
> Este repositorio contiene, como **evidencia**, el instalador y el ejecutable
> originales infectados (`lumabar-1.2.29-64-bit.msi`, `EXE/`). Están excluidos de
> git y **no deben ejecutarse fuera de un entorno aislado**.

---

## 1. Qué es este proyecto

| Elemento | Descripción |
| :--- | :--- |
| `lumabar-clone/` | Reconstrucción: frontend original (1 parche de una línea) + backend Rust nuevo |
| `INFORME_FORENSE.md` | Peritaje técnico del binario original (DPAPI, keyhook, red) |
| `extracted/` | Evidencias: desensamblado, pseudocódigo Ghidra, tablas MSI, hashes |
| `lumabar-backend/` | Desensamblado por módulo (no es código fuente Rust) |
| `instaladores/` | MSI y NSIS generados por el build reconstruido |
| `capturas/` | Material gráfico de referencia |

El informe forense concluye que el binario original:

1. Descifraba con `CryptUnprotectData` la clave maestra de Cursor/Chromium y leía
   `state.vscdb` para extraer tokens de sesión.
2. Instalaba un hook global de teclado (`SetWindowsHookExW` con `WH_KEYBOARD_LL`).
3. Se hacía pasar por `claude-code/2.0.0` para consultar cuotas en Anthropic.
4. No estaba firmado y descargaba un binario remoto sin verificación de hash.

La reconstrucción **elimina 1–3** y **no reproduce 4** (no descarga ejecutables);
los instaladores propios siguen sin firma, por lo que SmartScreen advierte.

---

## 2. Qué se conserva exacto

- **Frontend original**: `lumabar-clone/dist/` es el bundle Vite/React recuperado,
  con sus fuentes SF Pro, iconos y CSS. Solo se cambió una línea (§4 de
  `lumabar-clone/README.md`): un `null` de temperatura ya no se pinta como `0 °C`.
  `src-tauri/tests/bundle_patches.rs` falla si esa corrección se pierde al
  reconstruir `dist/`, y `scripts/patch-frontend.py` la reaplica.
- **Superficie IPC**: los **236 comandos** invocados por el frontend tienen
  respuesta en `commands.rs` / `lib.rs`.
- **Comportamiento del dock**: ventana transparente always-on-top, región de
  clic-through (`SetWindowRgn`), miniaturas DWM, iconos reales de Shell32.

---

## 3. Cero mocks: qué fuente usa cada widget

No hay precios, perfiles, dispositivos ni temperaturas de ejemplo. Si la fuente
no responde, el widget queda vacío con un mensaje explícito.

| Widget | Fuente real | Sin datos |
| :--- | :--- | :--- |
| Volumen / mute | Core Audio `IAudioEndpointVolume` | `available: false` |
| Reproductor | GSMTC (Windows.Media.Control) | `sessionActive: false`, `title: null` |
| Notas de voz | Micrófono real vía `waveIn` (winmm) | `status: "error"`, sin archivo |
| Wi-Fi | `netsh wlan` (interfaces, perfiles, redes) | lista vacía |
| Ethernet | `Get-NetAdapter` | lista vacía |
| Bluetooth | `Get-PnpDevice` + batería del dispositivo | `battery: null` |
| Clima | Open-Meteo + ipapi.co | error tipado |
| Cripto | Binance (ticker + klines) con respaldo CoinGecko | lista vacía |
| Divisas | open.er-api.com | `rate: null` |
| Hardware | `sysinfo` (+ `Components` para térmica) | `celsius: null` |
| Brillo | WMI `WmiMonitorBrightness` (paneles internos) | `null` + mensaje en la tarjeta |
| Salidas/sesiones de audio | Core Audio (`IMMDeviceEnumerator`, `IPolicyConfig`, `IAudioSessionManager2`) | listas vacías |
| Micrófono | `IAudioEndpointVolume` del endpoint de captura | `null` |
| Tiempo de pantalla | muestreo del proceso en primer plano (1 s; se omite tras 5 min sin entrada) | ceros hasta la primera muestra |
| LeetCode | GraphQL de LeetCode | `not_configured` / `error` |
| GitHub | REST/GraphQL con token del usuario | `not_configured` / `error` |
| Wallpapers | Unsplash con clave del usuario | `photos: []` + error |
| Consumo IA | DeepSeek balance / OpenAI usage con clave del usuario | `rows: []` + mensaje |

### IA sin robar credenciales

`ai_usage` usa **solo** claves que el usuario introduce en la app. Los
proveedores sin endpoint público de consumo (Anthropic, Gemini, GLM, Grok,
Cursor) devuelven un mensaje explicativo en lugar de cifras inventadas.

Esto queda comprobado por `src-tauri/tests/no_mocks.rs`, que **falla el build**
si reaparece cualquiera de los literales fabricados que existían antes
(`S25 de Jhon`, `unwrap_or(42.0)`, `fallback_stats`, `18450`, etc.) o cualquier
llamada de recolección de credenciales (`state.vscdb`, `WH_KEYBOARD_LL`, …).

---

## 4. Instalación y compilación

### Instalar

```bash
instaladores/lumabar-1.2.29-x64.msi
instaladores/lumabar-1.2.29-setup.exe
```

Ambos se regeneraron con el código actual (los antiguos `*-clean-*` se
reemplazaron). Siguen sin firma Authenticode.

### Compilar y verificar

```bash
cd lumabar-clone/src-tauri
cargo test          # incluye la política anti-mock
cargo tauri build   # MSI + NSIS
```

Requisitos: Rust 1.80+, Node 20+ (solo si se regenera el frontend), Tauri CLI v2.

---

## 5. Configuración de seguridad aplicada

- **CSP activa** en `tauri.conf.json` (antes `null`).
- **Settings cifrados** con DPAPI del usuario en
  `%LOCALAPPDATA%\lumabar\settings.dat`; migración automática del antiguo
  `settings.json` en claro y borrado del original.
- **`$schema` corregido** en `capabilities/default.json` (estaba como `""`).
- Binarios originales fuera de git (`EXE/`, `extracted/live-*`).

---

## 6. Alcance y límites

- **No existe el Rust original**: el backend es una reconstrucción conductual,
  no una descompilación. Se aproxima donde la evidencia alcanza.
- **Arranque, energía, audio y brillo son reales**: la entrada de arranque vive
  en `HKCU\...\Run`, el ahorro de energía usa `GetSystemPowerStatus`, las
  salidas y sesiones usan Core Audio, y el brillo usa WMI. El brillo devuelve
  `null` cuando la pantalla no se puede controlar (monitores externos).
- **Tiempo de pantalla** se muestrea en primer plano y se guarda en
  `%LOCALAPPDATA%\lumabar\screen_time.json`; no se inventan horas. No mide URLs
  del navegador.
- **La UI no se revisó visualmente**: se volcó el DOM en ejecución (dock y las
  110 tarjetas de la galería, 0 sin montar) y se comprobaron los payloads IPC,
  pero no se tomaron capturas.
- **La galería conserva los samples del bundle** en proveedores sin conectar
  (`$12k` Polar, `$3.1k` Stripe, `12K followers`). Son previews del frontend, no
  datos del backend, que devuelve `[]` o `not_configured`.
- **El bundle conserva endpoints del autor** (`api.web3forms.com`,
  `lumabar.xyz/api/report-upload`, `vercel.com/api/blob`) usados por el formulario
  de feedback. Se documentan en `lumabar-clone/README.md` §4; eliminarlos exigiría
  reescribir cientos de literales ajenos del bundle minificado.
- Redistribuir el frontend original es una decisión de copyright del titular del
  repositorio.

---

## 7. Propósito

Proyecto de auditoría de seguridad y preservación: documentar qué hacía el
software original, demostrar que la funcionalidad del dock es separable de sus
capacidades invasivas, y ofrecer una versión que solo muestra lo que puede medir.
