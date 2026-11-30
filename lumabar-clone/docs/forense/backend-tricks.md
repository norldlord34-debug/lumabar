# Trucos del backend por versión (F6)

Generado desde `docs/forense/msi_matrix.csv` con `python scripts/forensics/tricks_report.py`. No se ejecutó ningún binario: cada fila sale de extraer el `.exe` del MSI, hashearlo y buscar los literales en sus bytes y en el bundle JS que lleva embebido.

`exe` = el literal está en el ejecutable; `js` = solo aparece en el bundle descomprimido; `exe+js` = en ambos; `·` = ausente. La columna «desde» es la primera versión de la suite que lo contiene.


## Primera aparición y estado en 1.2.30

| Indicador | Literal | Lectura | Desde | En 1.2.30 |
| :--- | :--- | :--- | ---: | :--- |
| `state_vscdb` | `state.vscdb` | Base de estado de VS Code / Cursor | **1.0.1** | presente |
| `cursor_token` | `WorkosCursorSessionToken` | Token de sesión de Cursor | **1.0.1** | presente |
| `os_crypt` | `os_crypt` | Blob cifrado de Chromium | **1.2.10** | presente |
| `crypt_unprotect` | `CryptUnprotectData` | Descifrado DPAPI del usuario | **1.2.10** | presente |
| `set_windows_hook` | `SetWindowsHookEx` | Registro de hook global | **1.2.0** | presente |
| `wh_keyboard_ll` | `WH_KEYBOARD_LL` | Hook de teclado de bajo nivel (literal) | **—** | ausente |
| `claude_ua` | `claude-code/2.0.0` | User-Agent suplantado | **0.1.9** | presente |
| `anthropic_api` | `api.anthropic.com` | Destino de la suplantación | **0.1.9** | presente |
| `license_host` | `license.lumabar.xyz` | Licencia / telemetría del autor | **1.2.21** | presente |
| `ask_host` | `ask.lumabar.xyz` | Servicio de consultas del autor | **1.2.29** | presente |
| `web3forms` | `api.web3forms.com` | Relay de feedback | **0.1.9** | presente |
| `vercel_blob` | `blob.vercel-storage.com` | Subida de feedback a Vercel Blob | **—** | ausente |

## Matriz completa (42 versiones)

| Versión | state_vscdb | cursor_token | os_crypt | crypt_unprotect | set_windows_hook | wh_keyboard_ll | claude_ua | anthropic_api | license_host | ask_host | web3forms | vercel_blob |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| 0.1.9 | · | · | · | · | · | · | exe | exe | · | · | js | · |
| 0.1.10 | · | · | · | · | · | · | exe | exe | · | · | js | · |
| 0.1.11 | · | · | · | · | · | · | exe | exe | · | · | js | · |
| 0.1.12 | · | · | · | · | · | · | exe | exe | · | · | js | · |
| 0.1.13 | · | · | · | · | · | · | exe | exe | · | · | js | · |
| 0.1.14 | · | · | · | · | · | · | exe | exe | · | · | js | · |
| 1.0.0 | · | · | · | · | · | · | exe | exe | · | · | js | · |
| 1.0.1 | exe | exe | · | · | · | · | exe | exe | · | · | js | · |
| 1.0.2 | exe | exe | · | · | · | · | exe | exe | · | · | js | · |
| 1.1.0 | exe | exe | · | · | · | · | exe | exe | · | · | js | · |
| 1.1.1 | exe | exe | · | · | · | · | exe | exe | · | · | js | · |
| 1.2.0 | exe | exe | · | · | exe | · | exe | exe | · | · | js | · |
| 1.2.1 | exe | exe | · | · | exe | · | exe | exe | · | · | js | · |
| 1.2.2 | exe | exe | · | · | exe | · | exe | exe | · | · | js | · |
| 1.2.3 | exe | exe | · | · | exe | · | exe | exe | · | · | js | · |
| 1.2.4 | exe | exe | · | · | exe | · | exe | exe | · | · | js | · |
| 1.2.5 | exe | exe | · | · | exe | · | exe | exe | · | · | js | · |
| 1.2.6 | exe | exe | · | · | exe | · | exe | exe | · | · | js | · |
| 1.2.7 | exe | exe | · | · | exe | · | exe | exe | · | · | js | · |
| 1.2.8 | exe | exe | · | · | exe | · | exe | exe | · | · | js | · |
| 1.2.9 | exe | exe | · | · | exe | · | exe | exe | · | · | js | · |
| 1.2.10 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.11 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.12 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.13 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.14 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.15 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.16 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.17 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.18 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.19 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.20 | exe | exe | exe | exe | exe | · | exe | exe | · | · | js | · |
| 1.2.21 | exe | exe | exe | exe | exe | · | exe | exe | exe | · | js | · |
| 1.2.22 | exe | exe | exe | exe | exe | · | exe | exe | exe | · | js | · |
| 1.2.23 | exe | exe | exe | exe | exe | · | exe | exe | exe | · | js | · |
| 1.2.24 | exe | exe | exe | exe | exe | · | exe | exe | exe | · | js | · |
| 1.2.25 | exe | exe | exe | exe | exe | · | exe | exe | exe | · | js | · |
| 1.2.26 | exe | exe | exe | exe | exe | · | exe | exe | exe | · | js | · |
| 1.2.27 | exe | exe | exe | exe | exe | · | exe | exe | exe | · | js | · |
| 1.2.28 | exe | exe | exe | exe | exe | · | exe | exe | exe | · | js | · |
| 1.2.29 | exe | exe | exe | exe | exe | · | exe | exe | exe | exe | js | · |
| 1.2.30 | exe | exe | exe | exe | exe | · | exe | exe | exe | exe | js | · |

## Hosts que declara el frontend

Hosts `https://` distintos encontrados en el bundle principal de cada versión. Sirven para fechar la aparición de los servicios del autor en la UI, no para afirmar qué hace el backend con ellos.

| Versión | Hosts |
| :--- | :--- |
| 0.1.9 | https://api.coingecko.com, https://api.web3forms.com, https://app.dodopayments.com, https://buy.polar.sh, https://console.cloud.google.com, https://cursor.com, https://dashboard.stripe.com, https://datafa.st, https://developers.openai.com, https://docs.x.ai, https://finnhub.io, https://github.com, https://mail.google.com, https://platform.deepseek.com, https://polar.sh, https://react.dev, https://unsplash.com, https://vecta.io, https://www.google.com, https://www.tiktok.com, https://z.ai |
| 0.1.10 | https://api.coingecko.com, https://api.web3forms.com, https://app.dodopayments.com, https://buy.polar.sh, https://console.cloud.google.com, https://cursor.com, https://dashboard.stripe.com, https://datafa.st, https://developers.openai.com, https://docs.x.ai, https://finnhub.io, https://github.com, https://mail.google.com, https://platform.deepseek.com, https://polar.sh, https://react.dev, https://unsplash.com, https://vecta.io, https://www.google.com, https://www.tiktok.com, https://z.ai |
| 0.1.11 | https://api.coingecko.com, https://api.web3forms.com, https://app.dodopayments.com, https://buy.polar.sh, https://console.cloud.google.com, https://cursor.com, https://dashboard.stripe.com, https://datafa.st, https://developers.openai.com, https://docs.x.ai, https://finnhub.io, https://github.com, https://mail.google.com, https://platform.deepseek.com, https://polar.sh, https://react.dev, https://unsplash.com, https://vecta.io, https://www.google.com, https://www.tiktok.com, https://z.ai |
| 0.1.12 | https://api.coingecko.com, https://api.web3forms.com, https://app.dodopayments.com, https://buy.polar.sh, https://console.cloud.google.com, https://cursor.com, https://dashboard.stripe.com, https://datafa.st, https://developers.openai.com, https://docs.x.ai, https://finnhub.io, https://github.com, https://lumabar.xyz, https://mail.google.com, https://platform.deepseek.com, https://polar.sh, https://react.dev, https://unsplash.com, https://vecta.io, https://vercel.com, https://www.google.com, https://www.tiktok.com, https://z.ai |
| 0.1.13 | https://api.coingecko.com, https://api.web3forms.com, https://app.dodopayments.com, https://buy.polar.sh, https://console.cloud.google.com, https://cursor.com, https://dashboard.stripe.com, https://datafa.st, https://developers.openai.com, https://docs.x.ai, https://finnhub.io, https://github.com, https://lumabar.xyz, https://mail.google.com, https://platform.deepseek.com, https://polar.sh, https://react.dev, https://unsplash.com, https://vecta.io, https://vercel.com, https://www.google.com, https://www.tiktok.com, https://z.ai |
| 0.1.14 | https://api.coingecko.com, https://api.web3forms.com, https://app.dodopayments.com, https://buy.polar.sh, https://console.cloud.google.com, https://cursor.com, https://dashboard.stripe.com, https://datafa.st, https://developers.openai.com, https://docs.x.ai, https://finnhub.io, https://github.com, https://lumabar.xyz, https://mail.google.com, https://platform.deepseek.com, https://polar.sh, https://react.dev, https://unsplash.com, https://vecta.io, https://vercel.com, https://www.google.com, https://www.tiktok.com, https://z.ai |
| 1.0.0 | https://api.coingecko.com, https://api.web3forms.com, https://app.dodopayments.com, https://buy.polar.sh, https://console.cloud.google.com, https://cursor.com, https://dashboard.stripe.com, https://datafa.st, https://developers.openai.com, https://docs.x.ai, https://finnhub.io, https://github.com, https://lumabar.xyz, https://mail.google.com, https://platform.deepseek.com, https://polar.sh, https://react.dev, https://unsplash.com, https://vecta.io, https://vercel.com, https://www.google.com, https://www.tiktok.com, https://z.ai |
| 1.0.1 | https://api.coingecko.com, https://api.web3forms.com, https://app.dodopayments.com, https://buy.polar.sh, https://console.cloud.google.com, https://cursor.com, https://dashboard.stripe.com, https://datafa.st, https://developers.openai.com, https://docs.x.ai, https://finnhub.io, https://github.com, https://lumabar.xyz, https://mail.google.com, https://platform.deepseek.com, https://polar.sh, https://react.dev, https://unsplash.com, https://vecta.io, https://vercel.com, https://www.google.com, https://www.tiktok.com, https://z.ai |
| 1.0.2 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.1.0 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.1.1 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.0 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.1 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.2 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.3 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.4 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.5 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.6 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.7 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.8 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.9 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.10 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.11 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.12 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.13 | https://api.coingecko.com, https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vecta.io, https://vercel.com, https://www.google.com |
| 1.2.14 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.15 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.16 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.17 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.18 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.19 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.20 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.21 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.22 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.23 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.24 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.25 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.26 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.27 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.28 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.29 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |
| 1.2.30 | https://api.web3forms.com, https://buy.polar.sh, https://chatgpt.com, https://claude.ai, https://cursor.com, https://github.com, https://lumabar.xyz, https://mail.google.com, https://outlook.live.com, https://outlook.office.com, https://react.dev, https://search.google.com, https://vercel.com, https://www.google.com |

## Lo que el clon no reproduce

Ninguna de estas rutas existe en `lumabar-clone`: `tests/no_mocks.rs` falla el build si reaparecen los marcadores prohibidos, y el backend no lee credenciales de terceros, no instala hooks globales, no suplanta el User-Agent de Claude y no llama a los servicios del autor. La matriz existe para demostrar qué se dejó fuera y desde cuándo el original lo tenía.

Cuando un indicador aparece en la tabla pero no en el `.exe` de 1.2.30, el literal vive solo en el bundle: es la UI la que nombra el servicio, y el binario lo consume por parámetro. Esa distinción está en la columna de cada fila.

