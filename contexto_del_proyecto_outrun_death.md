# Proyecto: Outrun Death (Arena FPS Minimalista para Android)

> **Nombre de trabajo:** **Outrun Death** (provisional, aprobado el 2026-12-30). Reemplaza al nombre anterior "DOOM Express". Ver `docs/decisions/ADR-001-nombre-de-trabajo-outrun-death.md`.
>
> **Estado:** MVP **v0.1.0** publicado (2026-12-30). Landing: https://miravosqueinteresante.github.io/outrun-death/ · Release: https://github.com/miravosqueinteresante/outrun-death/releases/tag/v0.1.0 · Métricas: `docs/metrics.md` · Spec/plan/ADRs en `docs/`. La release `v0.1.0` es build de prueba firmada con clave debug; el keystore propio en GitHub Secrets queda pendiente.

## 1. Visión General
* **Objetivo:** Crear un juego Android de acción frenética en primera persona estilo FPS clásico de los 90 (inspiración: *DOOM*, 1993) que sea **simple, ultra liviano (< 5 MB), offline-first y gratis de construir**.
* **Motor / Enfoque técnico:** Raycasting 2D (algoritmo DDA) sobre un framebuffer de software en **Rust** (núcleo determinista) presentado a 60 FPS mediante una capa Android en **Kotlin + SurfaceView/Canvas** (sin motores 3D pesados como Unity/Unreal ni assets externos pesados).
* **Filosofía de diseño:** Partidas rápidas de 45 a 90 segundos, cero laberintos aburridos, controles táctiles sin fricción y alto contraste visual.
* **Distribución:** repositorio en GitHub (`outrun-death`), página de presentación en GitHub Pages con botón de descarga, y APK publicado en GitHub Releases.

---

## 2. Arquitectura y Renderizado (Realidad Técnica)
Stack acordado: **Rust core (`cdylib`) + shell Kotlin/Canvas + Gradle + `cargo-ndk`**. Ver `docs/decisions/ADR-002-arquitectura-rust-kotlin.md`.

* **Núcleo Rust (`core/`):**
  * Máquina de estados determinista: mapa, jugador, colisiones, entidades, oleadas, combo, score, proyectiles y eventos.
  * Raycasting DDA renderizado a un framebuffer RGBA de baja resolución (`320x180`) con sombreado por distancia.
  * Exportado como `cdylib` con API JNI mínima (`init`, `resize`, `update`, `render`, estado para HUD).
* **Capa Android (`android/`):**
  * `MainActivity` + `SurfaceView`/`Canvas` (sin Compose) para presentar el framebuffer escalado con filtro nearest-neighbor.
  * HUD y controles dibujados con `Canvas`: `WAVE`, `COMBO`, `SCORE`, `HP`, minimapa circular, joystick, botón `DASH`.
  * Entrada táctil, hápticos (`Vibrator`) y audio sintetizado (`AudioTrack`, sin WAV/MP3).
  * `minSdk 26`, `compileSdk 37.1`, `targetSdk 36`; APK inicial `arm64-v8a` para cuidar el límite de 5 MB.
* **Mapa:** Matriz 2D determinista de `16x16` con 4 columnas de cobertura y pasillos anchos para hacer *strafe*.
* **Techo y suelo:** Colores planos (techo negro, suelo gris oscuro) para maximizar el rendimiento y la legibilidad.
* **Paredes:** Color sólido con bordes definidos o texturas pixeladas procedurales simples (`16x16` o `32x32` generadas por código).
* **Entidades (*billboards*):** Sprites 2D planos (pixel art simple o formas geométricas de alto contraste) que siempre miran hacia la cámara.
* **Audio:** Efectos sintetizados por código (osciladores/ruido blanco para escopetazo, *hitmarker* y explosión). Sin archivos MP3/WAV externos.

---

## 3. Mecánicas y Bucle de Juego (*Core Loop*)
* **Regla principal ("Sangre = Combo"):** Quedarse quieto significa morir. Matar enemigos encadena un multiplicador (`x2`, `x3`, `x4`...) que se reinicia si pasan 3 segundos sin bajas. Cada baja suelta un orbe de energía que recupera un poco de vida.
* **Controles táctiles cero fricción:**
  * **Mitad izquierda:** *Joystick* virtual flotante para movimiento y *strafe*.
  * **Mitad derecha:** Deslizar (*swipe*) para girar la cámara horizontalmente (sin apuntado vertical, fiel al FPS clásico original).
  * **Auto-fire:** Cuando un enemigo cruza el centro de la mira, el arma dispara automáticamente.
  * **Botón único (Dash):** Esquiva rápida con *cooldown* corto.
* **Tipos de entidades (solo 3 para mantenerlo simple):**
  1. **Imp (Rojo):** Perseguidor rápido que corre en línea recta hacia el jugador.
  2. **Ojo / Torreta (Amarillo):** Enemigo a distancia que dispara proyectiles lentos y visibles para esquivar.
  3. **Barril Explosivo (Naranja):** Estático; al recibir un disparo explota e inflige daño en área.
* **Feedback (*Game Feel*):** Retroceso visual del arma 2D en la parte inferior central, *flash* de impacto, partículas de chispas, vibración corta (`HapticFeedback`) y reinicio instantáneo al morir.

---

## 4. Interfaz de Usuario (HUD)
* **Superior:** Oleada actual (`WAVE`), multiplicador (`COMBO x5`) con barra de tiempo, y puntuación (`SCORE`).
* **Inferior izquierda:** Indicador de vida (`HP %`) y munición/estado.
* **Inferior centro:** Minimapa radar circular simple (punto verde = jugador, puntos rojos = enemigos) y sprite del arma.
* **Inferior derecha:** Botón circular de `DASH`.

---

## 5. Prompt Base para OpenCode

Copia y pega el siguiente prompt en OpenCode para generar el MVP inicial:

> Crea **Outrun Death**, una app/juego Android liviano y offline-first de acción frenética en primera persona estilo FPS clásico de los 90 (inspirado en DOOM), con **núcleo de simulación y raycasting 2D (DDA) en Rust** y **capa Android en Kotlin con `SurfaceView`/`Canvas`**, sin motores 3D pesados ni dependencias/assets externos.
>
> **Requisitos del MVP:**
> 1. **Mapa:** Arena simétrica en una matriz de `16x16` con 4 columnas de cobertura y pasillos anchos.
> 2. **Renderizado:** Raycasting DDA en Rust hacia un framebuffer RGBA de baja resolución (`320x180`), escalado a pantalla completa con filtro nearest-neighbor. Paredes con sombreado por distancia (niebla negra al fondo), suelo gris oscuro plano y techo negro plano. Entidades como *billboards* 2D de alto contraste.
> 3. **Controles móviles:**
>    - Mitad izquierda de la pantalla: joystick virtual flotante para moverse y hacer *strafe*.
>    - Mitad derecha: deslizar para girar la cámara horizontalmente (sin eje vertical).
>    - Botón circular inferior derecho: `DASH` con enfriamiento corto.
> 4. **Combate y Game Feel:**
>    - *Auto-fire* cuando un enemigo cruza el centro de la mira horizontal.
>    - Sprite/gráfico 2D de escopeta en la parte inferior central con animación de retroceso y fogonazo.
>    - *Flash* de impacto, partículas simples y vibración háptica (`HapticFeedback`) al disparar o recibir daño.
> 5. **Entidades (3 tipos):**
>    - Enemigo perseguidor rápido (rojo) que avanza hacia el jugador.
>    - Enemigo tirador (amarillo) que lanza proyectiles lentos esquivables.
>    - Barril explosivo (naranja) que detona con daño en área al recibir un disparo.
> 6. **Bucle de juego y HUD:**
>    - Sistema de oleadas infinitas con dificultad creciente.
>    - Contador de combo que aumenta con cada baja y se resetea tras 3 segundos sin bajas.
>    - Las bajas curan un pequeño porcentaje de vida.
>    - HUD minimalista: `WAVE`, `COMBO`, `SCORE`, `HP %`, radar/minimapa circular simple y botón `DASH`.
>    - Pantalla de muerte con reinicio instantáneo (< 300 ms).
> 7. **Audio:** Efectos de sonido básicos sintetizados por código (disparo de escopeta, impacto y explosión), sin archivos de audio externos.
>
> **Entrega esperada:** Estructura limpia, máquina de estados determinista separada del renderizado (núcleo Rust testeable + capa Kotlin delgada), código listo para compilar y ejecutar en Android, y base para publicar el APK en GitHub Releases con página de presentación en GitHub Pages.

---

## 6. Nombre e Identidad (decisión provisional)

* **Nombre de trabajo:** **Outrun Death** (dos palabras en inglés; "correr más rápido que la muerte").
* **Estado:** provisional desde el 2026-12-30, mientras avanza el desarrollo.
* **Motivo:** transmite velocidad + fatalidad con actitud de imperativo/desafío; evita la marca **DOOM** (id Software/ZeniMax) y el uso repetido de "Rend".
* **Búsqueda preliminar (2026-12-30):** sin videojuego llamado exactamente *Outrun Death* en los resultados; sí existen temas musicales homónimos (Storah, 2025; LOSS, 2026), lo que genera ruido de búsqueda.
* **Pendiente antes de fijarlo como definitivo:**
  * Verificación formal de marca (clase 9/41) en el mercado objetivo.
  * Revisión directa en Google Play, App Store, Steam e itch.io por nombre exacto.
  * Disponibilidad de dominio (`.com`, `.gg`, `.games`) y redes sociales.
* **Alternativas de respaldo:** *Bleed Fast*, *Die Loud*, *Spit Lead*, *Kill Gravity*.
* **Decisión registrada en:** `docs/decisions/ADR-001-nombre-de-trabajo-outrun-death.md`.

---

## 7. Repositorio, Página y Distribución (GitHub)

* **Repositorio:** `https://github.com/miravosqueinteresante/outrun-death` (público para habilitar GitHub Pages gratis).
* **GitHub Pages (solo presentación, NO juego online):** `https://miravosqueinteresante.github.io/outrun-death/` — landing estática con propuesta visual, características, capturas/GIF, requisitos y botón **"Descargar APK"**.
* **APK:** compilado en GitHub Actions (`cargo-ndk` + Gradle, release firmado) y adjuntado a un GitHub Release. La landing enlaza al asset estable `outrun-death.apk` de la última release.
* **Sin versión web jugable:** Pages ya no ejecuta el juego; solo invita a la descarga.
* **Estructura de carpetas prevista:**
  * `core/` — crate Rust (estado + raycasting + FFI).
  * `android/` — proyecto Gradle/Kotlin (shell, HUD, input, audio, hápticos).
  * `site/` — landing para GitHub Pages.
  * `docs/` — contexto, ADRs, specs, planes.
  * `.github/workflows/` — `pages.yml` y `android-release.yml`.
