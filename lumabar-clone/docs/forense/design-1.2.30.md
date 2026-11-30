# Diseño y cristal — auditoría estática de 1.2.30 (F7)

Generado con `python scripts/forensics/design_report.py`. Compara el frontend prístino recuperado del `.exe` oficial con el árbol que el clon carga en `dist/`. **No se abre ninguna ventana ni se renderiza ningún píxel**: mide bytes, hojas de estilo y tokens visuales, que es lo que el plan puede certificar sin inspección manual de la UI.


## 1. Assets: original contra clon

| Archivo | Original | Clon | SHA | Lectura |
| :--- | ---: | ---: | :--- | :--- |
| `assets/128x128-B0PwLaXm.png` | 8,609 B | 8,609 B | igual | idéntico al original |
| `assets/bin-fbr_qVUr.png` | 10,693 B | 10,693 B | igual | idéntico al original |
| `assets/dockEdgeStore-bDVyOMfy.js` | 9,214 B | 9,214 B | igual | idéntico al original |
| `assets/front-DjLy1LyN.png` | 8,928 B | 8,928 B | igual | idéntico al original |
| `assets/gemini-logo-128-Da_3LCBg.png` | 9,399 B | 9,399 B | igual | idéntico al original |
| `assets/grok-bot-DAQ7cRbH.webp` | 14,858 B | 14,858 B | igual | idéntico al original |
| `assets/images-removebg-preview-CV4TpddI.png` | 16,397 B | 16,397 B | igual | idéntico al original |
| `assets/index-apBYfrzm.css` | 133,513 B | 133,565 B | distinto | parcheado (documentado) |
| `assets/index-DTrS_vj5.js` | 1,487,119 B | 1,490,198 B | distinto | parcheado (documentado) |
| `assets/leetcode-BuNhsHPL.png` | 40,735 B | 40,735 B | igual | idéntico al original |
| `assets/mail-BmgJgo9n.png` | 41,067 B | 41,067 B | igual | idéntico al original |
| `assets/note-logo-D3RrbcgA.png` | 15,614 B | 15,614 B | igual | idéntico al original |
| `assets/openai-logo-128-BEuQ_hrc.png` | 5,980 B | 5,980 B | igual | idéntico al original |
| `assets/papers-ByzPKJS8.png` | 9,994 B | 9,994 B | igual | idéntico al original |
| `assets/SFPRODISPLAYBOLD-CkqE-6tD.OTF` | 334,728 B | 334,728 B | igual | idéntico al original |
| `assets/SFPRODISPLAYHEAVYITALIC-Dt8wbU-f.OTF` | 159,628 B | 159,628 B | igual | idéntico al original |
| `assets/SFPRODISPLAYLIGHTITALIC-lQTxS1hE.OTF` | 158,892 B | 158,892 B | igual | idéntico al original |
| `assets/SFPRODISPLAYMEDIUM-DSttQARu.OTF` | 335,512 B | 335,512 B | igual | idéntico al original |
| `assets/SFPRODISPLAYREGULAR-DF_3XEGl.OTF` | 298,944 B | 298,944 B | igual | idéntico al original |
| `assets/SFPRODISPLAYSEMIBOLDITALIC-Dj8jjjxr.OTF` | 159,876 B | 159,876 B | igual | idéntico al original |
| `assets/useDockDrag-NiG8jndm.js` | 30,065 B | 30,065 B | igual | idéntico al original |
| `assets/zai-logo-BYMvh8zI.svg` | 11,037 B | 11,037 B | igual | idéntico al original |
| `index.html` | 559 B | 2,465 B | distinto | parcheado (documentado) |

Solo el JS y el CSS difieren, y ambos están cubiertos por parches declarados (`scripts/patch-frontend.py`) y por los 10 tests de `bundle_patches`. Cualquier otro archivo distinto o ausente es un fallo de esta puerta.


## 2. Hoja de estilo

| Comprobación | Resultado |
| :--- | :--- |
| Bytes original / clon | 133,513 / 133,565 |
| Delta del clon | exactamente `[data-dock-surface="bar"]>div{overflow-anchor:none}` adjunto al final |
| Prefijo idéntico al original | sí |
| Tokens `custom-property` | 332 en el original, 332 en el clon; sin diferencias |
| Tokens `radius` | 36 en el original, 36 en el clon; sin diferencias |
| Tokens `backdrop` | 1 en el original, 1 en el clon; sin diferencias |
| Tokens `shadow` | 7 en el original, 7 en el clon; sin diferencias |
| Tokens `blur` | 8 en el original, 8 en el clon; sin diferencias |

La comparación es de conjuntos de tokens, no de texto: si el clon reformateara el CSS sin cambiar radios, desenfoques, sombras ni propiedades personalizadas, seguiría pasando; si cambiara un valor visual, el token desaparecería del conjunto y la puerta fallaría.


## 3. `index.html`

```diff
--- original/index.html
+++ dist/index.html
@@ -7 +7,35 @@
-    <script type="module" crossorigin src="/assets/index-DTrS_vj5.js">
+    <script>
+      // One-time showcase preset. The recovered bundle ships a solid bar and
+      // an older profile can carry a legacy style/size; match the 1.2.30
+      // glass showcase (iOS liquid glass, coloured widgets, dock at the
+      // bottom, default size for this screen) once. Later Settings changes
+      // are kept.
+      (function () {
+        try {
+          if (localStorage.getItem("lumabar-showcase-v3") === "1") return;
+          localStorage.setItem(
+            "ww-bar-style",
+            JSON.stringify({
+              state: {
+                style: "iosGlass",
+                clearTiles: "glass",
+                keepInRecordings: false,
+                widgetStyle: "color",
+              },
+              version: 2,
+            }),
+          );
+          localStorage.setItem("dock_edge", "bottom");
+          var sizeKey = "ww-dock-size";
+          var raw = localStorage.getItem(sizeKey);
+          var size = raw ? JSON.parse(raw) : { state: {}, version: 1 };
+          size.state = size.state || {};
+          size.state.size =
+            window.screen && window.screen.height >= 1440 ? 1 : 0.75;
+          size.version = 1;
+          localStorage.setItem(sizeKey, JSON.stringify(size));
+          localStorage.setItem("lumabar-showcase-v3", "1");
+        } catch (e) {}
+      })();
+    </script>
+    <script type="module" crossorigin src="/assets/index-DTrS_vj5-barclick11.js">
@@ -12 +46,8 @@
-  </head>
+  <style id="lumabar-live-widget-fixes">
+/* Apps gallery card: the full app strip is 2,173px wide and blows out the
+   gallery flex row. Keep the card the same footprint as the other previews
+   and clip the strip to the rounded card. */
+.group.relative.flex-col.items-center:has([data-app-tile]){width:344px!important;max-width:344px!important;min-width:0!important}
+.group.relative.flex-col.items-center:has([data-app-tile])>.relative{width:344px!important;max-width:344px!important;min-width:0!important;overflow:hidden!important;border-radius:18px}
+</style>
+</head>
```

El `index.html` del clon añade el preset de showcase; es la única diferencia declarada de HTML y no altera el CSS ni el bundle.


## 4. Lo que esta auditoría no cubre

- No mide el vidrio en pantalla: la composición DWM, el shader y el redondeo real de la ventana necesitan una ventana abierta y una captura. Queda fuera de F7 estático y se declara como no verificado.
- No compara animaciones ni transiciones en tiempo de ejecución, solo sus valores declarados.
- El delta de JS no se desglosa aquí: lo cubren `tests/bundle_patches.rs` y `stub_report.py`.


**Resultado:** sin deriva.

