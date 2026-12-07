# ADR 001: Renderizador 3D del cliente nativo

- **Estado:** aceptada
- **Fecha:** 2026-12-08
- **Issues:** #37 (ADR) · #38 (base GPU) · #39 (terreno) · #40 (cámara) · #41 (objetos) · #42 (modelos, backlog)

## Contexto

El cliente nativo (`rs2009-client`) hoy renderiza el mundo en 2D top-down
(cámara tipo minimapa) sobre un framebuffer por software (`softbuffer`), con
HUD, chat y paneles dibujados a mano. El siguiente hito del juego es el mundo
3D real: terreno con altura, objetos y, a largo plazo, modelos y animaciones
del cache 530.

El cliente ya tiene: loop winit propio, input, sesión de red contra el
servidor, lector de cache 530 (terreno + locs + XTEA) y tests headless que se
ejecutan en CI sin GPU.

## Opciones consideradas

### 1. Bevy (engine completo)

Ecosistema grande, plugins, cámara/transform/assets resueltos, WGSL a medida
posible vía custom materials.

**En contra para este proyecto:**

- Su valor añadido es el PBR/escenas/ECS — pero el look RS 530 es *triángulos
  con color por vértice iluminados por CPU*: acabaríamos escribiendo los
  mismos shaders WGSL propios, más la ceremonia ECS encima.
- Bevy posee el application loop y el app model: habría que reescribir
  `app.rs` alrededor de `App::new().add_plugins(...)`, tirando el loop winit
  que ya funciona.
- ~500 crates de dependencias: binarios y tiempos de build mucho mayores en
  los 3 workflows de CI (Linux/Windows/macOS) que hoy producen zips de ~3 MB.
- Historial de rupturas de API entre versiones (0.13 → 0.14 → 0.15 …), coste
  de mantenimiento continuo para un cliente de nicho.

### 2. wgpu directo (capa de gráficos, la base bajo Bevy)

API segura multiplataforma (Vulkan/Metal/D3D12/GL) y nada más: pipelines,
buffers, texturas y shaders WGSL, con control exacto del render.

**A favor:**

- Encaja en la arquitectura actual: mismo winit, mismo loop, mismo input; se
  sustituye solo el blit de `softbuffer` por una surface wgpu.
- El pipeline RS es a medida por definición (formatos de cache propios,
  iluminación por cara estilo RS): wgpu nos deja escribir exactamente eso sin
  capas intermedias.
- Dependencia contenida (compila rápido, binarios pequeños) y API estable.
- La UI por software (HUD/chat/fuentes con `fontdue`) se mantiene tal cual y
  se compone sobre el mundo 3D como textura: un solo pipeline simple.

**En contra:** más boilerplate que un engine (buffers/pipelines a mano), pero
nuestro caso de uso es un pipeline pequeño y conocido.

### 3. Renderer 3D por software puro (como el cliente original de 2004)

Cero dependencias, fidelidad máxima al original.

**En contra:** CPU-bound — el original optimizaba a mano en Java y aun así
limitaba resolución/alcance; penaliza el zoom-out y las resoluciones
modernas. Se mantiene como *fallback*, no como camino principal.

### 4. Reutilizar algo ya hecho

Búsqueda en GitHub/web: no existe ningún renderer 3D de RS2 rev 530 en Rust
reutilizable. Referencias útiles (no reutilizables directamente):

- `runejs/refactored-client-435` (Java): el renderer sube el terreno de la
  región una vez y dibuja entero cada frame; las entidades se streamean.
  Confirmación de que la arquitectura "malla estática por región + cola
  dinámica de entidades" es el diseño correcto.
- `weirdgloop/rs3-modelviewer` (TS): decodifica modelos del cache a meshes.
- `jimvdl/rs-cache` (Rust): solo lectura de cache (ya tenemos la nuestra).

**Conclusión:** cualquier camino era escribir el renderer a medida; la única
decisión real era engine vs capa de gráficos.

## Decisión

**wgpu directo**, con:

1. Un módulo GPU dentro de `rs2009-client` (no un crate aparte todavía):
   surface sobre la ventana winit, un pipeline de triángulos con color por
   vértice, y compositing del HUD por software como textura encima del mundo.
2. El renderer por software queda como fallback intacto (`--renderer sw`),
   es lo que corre en CI/headless y el plan B si no hay adaptador GPU.
3. Malla de terreno por chunk (estática, se re-arma al cambiar de región) +
   cola dinámica para entidades, siguiendo el patrón del cliente 435 Java.
4. Cámara perspectiva estilo RS (yaw/pitch/zoom orbitando al jugador) con
   picking por intersección rayo-plano para conservar click-para-caminar.

## Consecuencias

- Control total del pipeline y dependencias mínimas; los zips de release
  siguen livianos.
- Escribimos y mantenemos el boilerplate de buffers/pipelines nosotros.
- Si más adelante el proyecto quisiera editor/escenas/herramientas, Bevy
  podría reevaluarse como *herramienta aparte*, no como núcleo del cliente.

---

## Postdata (estado de la implementación)

La decisión de wgpu se completó tal cual: terreno real (#39), cámara RS
(#40) y, sobre la misma cola dinámica, **objetos del mundo como modelos
reales del cache** (#41) y **NPCs/jugador como modelos compuestos
animados con secuencias reales** (#42) — 45.460 de los 45.469 modelos
del index 7 decodifican byte-exacto. Bevy nunca hizo falta.
