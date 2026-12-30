# Estado de la reescritura al 30 de diciembre de 2026

Esta revisión toma como base `2943518`, la rama de la PR #139 y los issues
abiertos del repositorio. Los cambios posteriores necesitan su propia
validación. La reescritura completa sigue pendiente. El lanzamiento de una
partida nativa y la disponibilidad de módulos de contenido cubren parte de
la experiencia original.

## Referencias y límites de la auditoría

- El issue #71 contiene una medición histórica del 9 de diciembre de 2026
  contra `ff29233`. Sus cantidades de habilidades, contenido y pruebas
  necesitan una nueva medición antes de presentarse como cifras actuales.
- La API de GitHub permitió leer el fork del servidor
  `lavilao/2009scape-rs`, rama `master`, revisión
  `5740022364c92af0c6b9eb763d927e78bce16862`.
- La API de GitHub permitió leer el espejo del cliente
  `Pazaz/RT4-Client`, rama `master`, revisión
  `5f83213ebb08288c65f56ca64312ed628d86d1c5`. Es una referencia adicional.
  Su equivalencia completa con la revisión de GitLab usada anteriormente
  requiere comparación.
- El respaldo local de `rust-checks` registra las referencias originales
  `2009scape/rt4-client` en `61b952d2b46132b9a5d696f4e0c4c0df75c7f6d2`
  y `2009scape/2009scape` en `86f4fa950f1789f2795160cdc5e54b3670606273`.
  También registra que el arnés Java temporal original dejó de existir.
  La reconstrucción guardada permanece sin validar.
- Esta auditoría utiliza lectura de código y resultados registrados.
  La compilación, lint y ejecución de pruebas Rust corresponden a GitHub
  Actions. No se ejecutó ninguna compilación local para este documento.

## Matriz de cobertura

| Área | Evidencia en Rust | Trabajo abierto |
| --- | --- | --- |
| Partida nativa | Lanzador, servidor, SQLite, sesión, mundo, modelos y renderizado en `rs2009-launcher`, `rs2009-server` y `rs2009-client` | Verificar cada función durante una sesión prolongada con la caché original |
| Creación y aspecto | `protocol/src/appearance.rs`, `server/src/world/tutorial.rs`, `client/src/models.rs`, `client/src/game.rs` | Validar visualmente dos diseños distintos y los cambios de la PR #139 para #61 |
| Chat público nativo | `WorldState::stream_players`, `WorldState::chat`, eventos `Nearby` y `Speech` | Validar la PR #139, completar controles del chat y paridad del HUD en #62 |
| Iconos de objetos | Trabajo en curso en `client/src/item_icons.rs` | Integración, caché real y paridad de proyección para #63 |
| Audio | Música y jingles en `client/src/audio.rs`, nueva cola PCM en PR #139 | Validación de audio en el equipo, sintetizador de efectos #64 y catálogo/desbloqueos del jukebox #89 |
| Habilidades | Módulos de skilling, agility, herblore, thieving, fletching y runecrafting en `server/src` | Slayer #68, Farming #69, Construction #72, Hunter #74 y Summoning #76 |
| Combate | `server/src/combat.rs`, `conditions.rs`, `skills.rs` | Ranged #73, libros de magia #78 y capas #96 |
| Quests | `server/src/quests.rs` y hooks en `world.rs` | Paquetes regionales #80, #81, #83, #86 y #87 |
| Viajes y regiones | Caminata, carrera, puertas y teletransportes puntuales | Red de transporte #77 y manejadores regionales #104 |
| Actividades | Infraestructura de diálogos, objetos, combate y quest stages | Minijuegos #82, #84, #85, Treasure Trails/randoms #102, actividades/eventos #103 y diarios #79 |
| Banco y comercio | Banco básico, tiendas, intercambio entre jugadores y libro de órdenes GE | Paridad del banco #94 e interfaz/flujo de ofertas GE #95 |
| Social | Chat público y trade nativos | Amigos, ignorados y privados #99, clanes #97 |
| Interfaces | Decoder de widgets, sprites, paneles y barra de pestañas | Ajustes/emotes #93, mapa #88, HUD #62 y los paneles asociados a otros sistemas |
| Transporte RT4 | Tablas, login RSA, JS5, escena básica y adaptadores en `protocol/src/rt4`, `server/src/rt4.rs`, `client/src/rt4.rs` | Auditoría y compatibilidad completa #105 |

Las rutas de la tabla son relativas a `rust/crates`. El estado de un issue
abierto identifica una obligación pendiente. Cada implementación parcial
requiere contrastarse con todos sus criterios de aceptación.

## Interoperabilidad que permanece pendiente

`docs/rt4-compatibility.md` distingue los tres pares de programas.
`rust/tests/rt4.sh` y `rust/tests/Rt4Peer.java` ejercitan pares de prueba
Java/Rust, claves temporales y un conjunto reducido de paquetes. La
documentación registra una prueba previa del LoginManager Java original
hasta la reconstrucción inicial del mapa. Una sesión jugable completa con
cada programa Java original sigue pendiente de verificación.

El código muestra estos límites concretos en #105.

| Componente | Cobertura actual | Siguiente extensión |
| --- | --- | --- |
| `protocol/src/rt4/scene.rs`, `Scene::update` | Posición del jugador local | Lista de jugadores visibles, altas, bajas, movimiento y máscaras, con estado por índice |
| `scene.rs`, `Scene::player` | Posición local y máscara de apariencia opcional | Aspecto actualizado, animaciones, impactos y chat para cada jugador |
| `scene.rs`, `npcs` | Lista/posición/tipo de NPC | Leer máscaras completas, atributos de combate, animaciones y texto |
| `server/src/rt4.rs`, `View::snapshot` | Aspecto local al entrar, NPCs básicos, skills, energía, inventario y equipo | Sincronización incremental de actores y demás sistemas de juego |
| `server/src/rt4.rs`, recepción del canal nativo | Traducción de `OPCODE_MESSAGE` | Traducir eventos requeridos por los sistemas compatibles, incluidas las nuevas apariencias y el chat |
| `client/src/rt4.rs`, `State::encode` | Walk, hablar/atacar NPC, comandos y varias acciones de inventario | Chat público normal, interfaces, objetos del mundo y el resto de comandos |
| `client/src/rt4.rs`, `State::receive` | Región, posición local, NPCs, skills, mensajes, energía y contenedores | Máscaras de actores, interfaces, gráficos, sonidos y demás paquetes auditados |
| Arnés de protocolo | Pares Java de prueba en Actions | Sesiones capturadas de los programas originales, comparación byte a byte y reproducción |

El criterio de #105 exige auditar todas las entradas y salidas y reproducir
una sesión 530 con los mismos bytes. Las pruebas actuales permiten detectar
regresiones en el subconjunto implementado. Completar ese criterio requiere
ampliar tanto los codecs como las pruebas originales.

## Evaluación del issue #61

La PR #139 contiene los elementos funcionales de su aceptación en el
transporte nativo.

- `WorldState::stream_players` incluye los diseños de jugadores cercanos.
- El cliente compone los modelos con esos diseños y mantiene sus animaciones.
- El servidor emite texto de historial y un evento de voz sobre la cabeza.
- `public_speech_draws_once_and_expires_without_hiding_history` comprueba
  texto amarillo, expiración y conservación del historial.
- `nearby_appearance_speech_and_departure` comprueba un diseño diferente,
  deduplicación, distribución del texto y retirada por cambio de plano.
- `nearby_players_chat_movement_and_logout_over_tcp` ejercita dos sesiones
  reales contra el servidor.

El cierre necesita Actions satisfactorio para el commit integrado y una
comprobación visual de los modelos con dos diseños distintos. Esta revisión
del código no establece que esos pasos hayan terminado. La paridad RT4
asociada sigue en #105.

## Secuencia de implementación recomendada

1. Integrar y validar la PR #139 y los iconos de objetos. Ejecutar los
   binarios y pruebas de caché producidos por Actions. Resolver los criterios
   verificables de #61, #62 y #63 antes de cerrar cada issue.
2. Portar el wordpack Huffman de chat como una unidad acotada de #105.
   Añadir vectores de bytes originales, truncamiento, límites de longitud y
   detección de tablas inválidas. Usar el recurso de caché original.
3. Añadir `CHAT_MESSAGE` entrante 237 y el envío del cliente Rust. En
   `Decoders530.kt` original se leen prefijo de efecto, sufijo, longitud
   smart y mensaje comprimido. Mantener los límites del servidor original.
4. Implementar las listas y máscaras de jugadores de RT4, incluido chat
   público. `Protocol.readExtendedPlayerInfo` original usa máscara `0x80`
   para chat, efectos LE, icono/rango, longitud y payload invertido.
   Usar vectores del original para los órdenes y transformaciones de bytes.
5. Completar máscaras NPC y hacer una partida prolongada en ambas
   direcciones Java/Rust desde un Codespace o Actions. Ampliar el arnés
   cada vez que se incorpore un paquete.
6. Portar sistemas completos por dependencias. Priorizar social, magia y
   viajes junto a sus interfaces, persistencia y pruebas de integración.
   Continuar con las habilidades y paquetes de contenido regional.
7. Actualizar #71 mediante una medición reproducible de funciones y
   contenido. Cerrar la meta únicamente después de validar sus paquetes
   pendientes y los tres pares de cliente/servidor requeridos.

Cada paso necesita sus propios commits y comprobaciones en Actions. Las
pruebas realizadas con pares simulados deben identificarse en los informes
de compatibilidad. La validación final incluye los programas originales.
