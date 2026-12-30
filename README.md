# Outrun Death

Arena FPS minimalista para Android: acción retro en primera persona, partidas de 45–90 segundos, raycasting 2D (DDA) a 60 FPS y menos de 5 MB de APK.

- **Núcleo:** Rust (`core/`) — máquina de estados determinista + raycasting a framebuffer.
- **Android:** Kotlin + `SurfaceView`/`Canvas` (`android/`) — HUD, controles táctiles, hápticos y audio sintetizado.
- **Distribución:** GitHub Releases (APK) + GitHub Pages (landing de presentación).

> **Estado:** pre-desarrollo. Nombre de trabajo *Outrun Death* (ver ADR-001).

## Documentación

- [Contexto del proyecto](contexto_del_proyecto_outrun_death.md)
- [ADR-001: nombre de trabajo](docs/decisions/ADR-001-nombre-de-trabajo-outrun-death.md)
- [ADR-002: arquitectura Rust + Kotlin/Canvas](docs/decisions/ADR-002-arquitectura-rust-kotlin.md)
- [Spec del MVP](docs/specs/2026-12-30-outrun-death-mvp.md)
- [Plan de implementación](docs/plans/2026-12-30-outrun-death-mvp.md)

## Toolchain

- Rust stable + targets Android (`aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`) + `cargo-ndk`
- Android NDK r29
- JDK 21, Android SDK 36/37.1, Gradle wrapper 9.9.2, AGP 9.5.3, Kotlin 2.4.21

## Estructura

```
core/       Núcleo Rust (estado + raycasting + FFI)
android/    Proyecto Android (Kotlin/Canvas)
site/       Landing para GitHub Pages
docs/       Contexto, ADRs, specs y planes
```

## Comandos

```bash
# Tests del núcleo
cargo test --manifest-path core/Cargo.toml

# Compilar .so para Android y APK debug
cd core && cargo ndk -t arm64-v8a -o ../android/app/src/main/jniLibs build --release
cd ../android && ./gradlew.bat :app:assembleDebug
```
